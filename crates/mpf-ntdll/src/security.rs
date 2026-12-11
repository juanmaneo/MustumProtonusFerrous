//! Safe models of pure security helpers from Wine `dlls/ntdll/sec.c`.
//!
//! Wine's ntdll test tree has no direct cases for the generic-mask and LUID
//! helpers; their behavior here follows the `sec.c` implementations. Security
//! descriptor RM-control helpers preserve the descriptor's RM byte and validity
//! bit semantics in safe absolute and self-relative views. Wine 11.22 marks both
//! RM-control exports as commented-out stubs in `dlls/ntdll/ntdll.spec`; these
//! helpers implement the native descriptor semantics rather than a Wine result.

use std::borrow::Cow;
use std::ffi::c_void;
use std::fmt;
use std::ptr::NonNull;

use crate::acl::rtl_valid_acl;
use crate::ntstatus::{
    NtStatus, STATUS_BAD_DESCRIPTOR_FORMAT, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER,
    STATUS_INVALID_SECURITY_DESCR, STATUS_NO_MEMORY, STATUS_SUCCESS, STATUS_UNKNOWN_REVISION,
};
use crate::sid::{rtl_length_sid, rtl_valid_sid};

/// `SECURITY_DESCRIPTOR_REVISION`, the current absolute descriptor version.
pub const SECURITY_DESCRIPTOR_REVISION: u8 = 1;
/// `SE_OWNER_DEFAULTED`: the owner SID was supplied by default.
pub const SE_OWNER_DEFAULTED: u16 = 0x0001;
/// `SE_GROUP_DEFAULTED`: the primary group SID was supplied by default.
pub const SE_GROUP_DEFAULTED: u16 = 0x0002;
/// `SE_DACL_PRESENT`: a discretionary ACL is present in the descriptor.
pub const SE_DACL_PRESENT: u16 = 0x0004;
/// `SE_DACL_DEFAULTED`: the discretionary ACL was supplied by default.
pub const SE_DACL_DEFAULTED: u16 = 0x0008;
/// `SE_SACL_PRESENT`: a system ACL is present in the descriptor.
pub const SE_SACL_PRESENT: u16 = 0x0010;
/// `SE_SACL_DEFAULTED`: the system ACL was supplied by default.
pub const SE_SACL_DEFAULTED: u16 = 0x0020;
/// `SE_RM_CONTROL_VALID`: the descriptor's reserved byte contains RM control data.
pub const SE_RM_CONTROL_VALID: u16 = 0x4000;
/// `SE_SELF_RELATIVE`: descriptor component fields are relative offsets.
pub const SE_SELF_RELATIVE: u16 = 0x8000;

/// Windows absolute `SECURITY_DESCRIPTOR` layout.
///
/// The component pointers are opaque and non-owning. `None` represents a null
/// pointer; these safe models never dereference the pointer fields.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SecurityDescriptor {
    /// Descriptor revision.
    pub revision: u8,
    /// RM-control byte when [`SE_RM_CONTROL_VALID`] is set; otherwise reserved.
    pub sbz1: u8,
    /// Descriptor control flags.
    pub control: u16,
    /// Opaque pointer to the owner SID, or null.
    pub owner: Option<NonNull<c_void>>,
    /// Opaque pointer to the primary group SID, or null.
    pub group: Option<NonNull<c_void>>,
    /// Opaque pointer to the system ACL, or null.
    pub sacl: Option<NonNull<c_void>>,
    /// Opaque pointer to the discretionary ACL, or null.
    pub dacl: Option<NonNull<c_void>>,
}

/// Windows `SECURITY_DESCRIPTOR_RELATIVE` header.
///
/// Each component field is a byte offset from the start of the descriptor; zero
/// represents a null component pointer. The offsets are returned as offsets by
/// safe accessors and are never dereferenced by this crate.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SecurityDescriptorRelative {
    /// Descriptor revision.
    pub revision: u8,
    /// RM-control byte when [`SE_RM_CONTROL_VALID`] is set; otherwise reserved.
    pub sbz1: u8,
    /// Descriptor control flags, including [`SE_SELF_RELATIVE`].
    pub control: u16,
    /// Offset to the owner SID, or zero.
    pub owner_offset: u32,
    /// Offset to the primary group SID, or zero.
    pub group_offset: u32,
    /// Offset to the system ACL, or zero.
    pub sacl_offset: u32,
    /// Offset to the discretionary ACL, or zero.
    pub dacl_offset: u32,
}

/// Borrowed view of either absolute or self-relative descriptor storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityDescriptorView<'a> {
    /// An absolute descriptor with opaque component pointers.
    Absolute(&'a SecurityDescriptor),
    /// A self-relative descriptor with component offsets.
    Relative(&'a SecurityDescriptorRelative),
}

/// Mutable view of either absolute or self-relative descriptor storage.
#[derive(Debug, PartialEq, Eq)]
pub enum SecurityDescriptorViewMut<'a> {
    /// An absolute descriptor with opaque component pointers.
    Absolute(&'a mut SecurityDescriptor),
    /// A self-relative descriptor with component offsets.
    Relative(&'a mut SecurityDescriptorRelative),
}

/// Header and borrowed component bytes for an absolute security descriptor.
///
/// Unlike [`SecurityDescriptor`], this safe view stores no raw component pointers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbsoluteSecurityDescriptorData<'a> {
    /// Descriptor revision, preserved without validation as in Wine.
    pub revision: u8,
    /// Reserved byte copied to the self-relative header.
    pub sbz1: u8,
    /// Control flags. [`SE_SELF_RELATIVE`] is invalid for this absolute view.
    pub control: u16,
    /// Owner SID bytes, or `None` for a null owner pointer.
    pub owner: Option<&'a [u8]>,
    /// Group SID bytes, or `None` for a null group pointer.
    pub group: Option<&'a [u8]>,
    /// SACL bytes, or `None` for a null SACL pointer. Length calculation counts it only when
    /// [`SE_SACL_PRESENT`] is set; conversion copies a non-null SACL pointer even without that flag.
    pub sacl: Option<&'a [u8]>,
    /// DACL bytes, or `None` for a null DACL pointer. Length calculation counts it only when
    /// [`SE_DACL_PRESENT`] is set; conversion copies a non-null DACL pointer even without that flag.
    pub dacl: Option<&'a [u8]>,
}

/// Safe input forms accepted by [`rtl_make_self_relative_security_descriptor`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfRelativeSecurityDescriptorSource<'a> {
    /// An absolute header with separately borrowed SID and ACL storage.
    Absolute(AbsoluteSecurityDescriptorData<'a>),
    /// Serialized self-relative bytes, beginning with a relative descriptor header.
    Relative(&'a [u8]),
}

/// Safe borrowed storage used to measure an absolute or self-relative security descriptor.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityDescriptorLengthSource<'a> {
    /// An absolute header with separately borrowed SID and ACL storage.
    Absolute(AbsoluteSecurityDescriptorData<'a>),
    /// Serialized self-relative bytes, beginning with a relative descriptor header.
    Relative(&'a [u8]),
}

/// Component storage and its in/out capacity for `RtlSelfRelativeToAbsoluteSD`.
#[derive(Debug)]
pub struct SecurityDescriptorOutputBuffer<'buffer, 'length> {
    /// Mutable component bytes, or `None` when no safe storage is supplied.
    pub buffer: Option<&'buffer mut [u8]>,
    /// In/out capacity; required even when this descriptor has no such component.
    pub length: Option<&'length mut u32>,
}

/// Safe input forms accepted by [`rtl_copy_security_descriptor`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityDescriptorCopySource<'a> {
    /// An absolute header and separately borrowed SID and ACL storage.
    Absolute(AbsoluteSecurityDescriptorData<'a>),
    /// Serialized self-relative bytes beginning with the relative descriptor header.
    Relative(&'a [u8]),
}

/// Destination storage accepted by [`rtl_copy_security_descriptor`].
#[non_exhaustive]
#[derive(Debug)]
pub enum SecurityDescriptorCopyDestination<'source, 'destination> {
    /// Owned component storage for an absolute descriptor.
    Absolute(&'destination mut CopiedAbsoluteSecurityDescriptor<'source>),
    /// Caller-provided backing for a self-relative descriptor.
    Relative(&'destination mut [u8]),
}

/// Safe result model for copying an absolute security descriptor.
///
/// Owner and group SIDs and present ACLs are independently owned copies. A non-null ACL whose
/// corresponding PRESENT control bit is clear remains borrowed, matching Wine's shallow pointer
/// copy for that field. A null ACL with its PRESENT bit set remains null; this avoids Wine's null
/// dereference in the absolute-descriptor copy path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopiedAbsoluteSecurityDescriptor<'a> {
    /// Descriptor revision.
    pub revision: u8,
    /// RM-control byte when [`SE_RM_CONTROL_VALID`] is set; otherwise reserved.
    pub sbz1: u8,
    /// Descriptor control flags.
    pub control: u16,
    /// Independently owned owner SID bytes, or `None` for a null pointer.
    pub owner: Option<Vec<u8>>,
    /// Independently owned primary group SID bytes, or `None` for a null pointer.
    pub group: Option<Vec<u8>>,
    /// Owned copy when `SE_SACL_PRESENT` is set; otherwise the original borrowed bytes.
    pub sacl: Option<Cow<'a, [u8]>>,
    /// Owned copy when `SE_DACL_PRESENT` is set; otherwise the original borrowed bytes.
    pub dacl: Option<Cow<'a, [u8]>>,
}

const SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH: u32 = 20;

/// Safe representation of a component pointer returned by a descriptor getter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityDescriptorComponent {
    /// An absolute descriptor's opaque component pointer.
    AbsolutePointer(Option<NonNull<c_void>>),
    /// A self-relative descriptor's component offset; `None` means zero.
    RelativeOffset(Option<u32>),
}

/// Initializes `descriptor` as an empty absolute security descriptor.
///
/// Matches Wine `RtlCreateSecurityDescriptor`: only revision
/// [`SECURITY_DESCRIPTOR_REVISION`] is accepted. An unsupported revision
/// returns [`STATUS_UNKNOWN_REVISION`] without modifying the descriptor.
#[must_use]
pub fn rtl_create_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    revision: u32,
) -> NtStatus {
    if revision != u32::from(SECURITY_DESCRIPTOR_REVISION) {
        return STATUS_UNKNOWN_REVISION;
    }
    *descriptor = SecurityDescriptor {
        revision: SECURITY_DESCRIPTOR_REVISION,
        ..SecurityDescriptor::default()
    };
    STATUS_SUCCESS
}

/// Reports whether `descriptor` is non-null and has revision 1, as Wine does.
///
/// Accepts either absolute or self-relative storage. Wine checks only the
/// descriptor pointer and revision; it does not inspect component pointers,
/// offsets, or referenced SID/ACL data.
#[must_use]
pub fn rtl_valid_security_descriptor(descriptor: Option<SecurityDescriptorView<'_>>) -> bool {
    descriptor.is_some_and(|security_descriptor_view| match security_descriptor_view {
        SecurityDescriptorView::Absolute(absolute_descriptor) => {
            absolute_descriptor.revision == SECURITY_DESCRIPTOR_REVISION
        }
        SecurityDescriptorView::Relative(relative_descriptor) => {
            relative_descriptor.revision == SECURITY_DESCRIPTOR_REVISION
        }
    })
}

/// Returns Wine 11.22's result for `RtlValidRelativeSecurityDescriptor`.
///
/// Wine's current implementation is a semi-stub: it ignores `length` and
/// `information`, delegates to [`rtl_valid_security_descriptor`], then compares
/// that boolean result to `STATUS_SUCCESS` (zero). Consequently, it returns
/// false for a revision-1 descriptor and true for a null descriptor or an
/// unsupported revision. It does not validate the relative flag, offsets, or
/// component data.
#[must_use]
pub fn rtl_valid_relative_security_descriptor(
    descriptor: Option<SecurityDescriptorView<'_>>,
    _length: u32,
    _information: u32,
) -> bool {
    !rtl_valid_security_descriptor(descriptor)
}

#[derive(Debug, Clone, Copy)]
struct SecurityDescriptorComponentData<'a> {
    bytes: &'a [u8],
    length: u32,
}

#[derive(Debug, Clone, Copy)]
enum SelfRelativeSecurityDescriptorPlan<'a> {
    Absolute {
        descriptor: AbsoluteSecurityDescriptorData<'a>,
        owner_component: Option<SecurityDescriptorComponentData<'a>>,
        group_component: Option<SecurityDescriptorComponentData<'a>>,
        sacl_component: Option<SecurityDescriptorComponentData<'a>>,
        dacl_component: Option<SecurityDescriptorComponentData<'a>>,
        required_length: u32,
        copy_length: u32,
    },
    Relative {
        descriptor_bytes: &'a [u8],
        required_length: u32,
    },
}

impl SelfRelativeSecurityDescriptorPlan<'_> {
    fn required_length(&self) -> u32 {
        match self {
            Self::Absolute {
                required_length, ..
            }
            | Self::Relative {
                required_length, ..
            } => *required_length,
        }
    }

    fn copy_length(&self) -> u32 {
        match self {
            Self::Absolute { copy_length, .. } => *copy_length,
            Self::Relative {
                required_length, ..
            } => *required_length,
        }
    }
}

/// Converts an absolute descriptor or copies a self-relative descriptor into `destination`.
///
/// `source` uses borrowed slices for components so this model never dereferences opaque pointers.
/// When the supplied capacity is too small, writes the required length before returning
/// [`STATUS_BUFFER_TOO_SMALL`], even if `destination` is `None`. On success, the input length is
/// preserved, and bytes beyond the descriptor remain untouched. Wine's self-relative input path
/// copies the computed prefix without rebasing offsets or validating the revision.
///
/// A malformed or truncated component returns [`STATUS_INVALID_SECURITY_DESCR`] without writing
/// the destination. Wine counts an ACL only when its PRESENT bit is set, but copies every non-null
/// ACL pointer. If that copy extends past the declared length, the Rust model requires the backing
/// slice to hold the full copy and otherwise reports [`STATUS_BUFFER_TOO_SMALL`] with the safe span.
///
/// # Status
/// Returns [`STATUS_SUCCESS`], [`STATUS_BUFFER_TOO_SMALL`], [`STATUS_INVALID_PARAMETER`], or
/// [`STATUS_INVALID_SECURITY_DESCR`].
#[must_use]
pub fn rtl_make_self_relative_security_descriptor(
    source: Option<SelfRelativeSecurityDescriptorSource<'_>>,
    destination_output: Option<&mut [u8]>,
    buffer_length: Option<&mut u32>,
) -> NtStatus {
    let Some(buffer_length_output) = buffer_length else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(source_value) = source else {
        return STATUS_INVALID_PARAMETER;
    };
    let plan = match self_relative_security_descriptor_plan(source_value) {
        Ok(plan) => plan,
        Err(status) => return status,
    };
    let required_length = plan.required_length();
    if *buffer_length_output < required_length {
        *buffer_length_output = required_length;
        return STATUS_BUFFER_TOO_SMALL;
    }
    let Some(destination_buffer) = destination_output else {
        return STATUS_INVALID_PARAMETER;
    };
    let copy_length = plan.copy_length();
    let copy_length_index = nt_length_to_usize(copy_length);
    let Some(destination_prefix) = destination_buffer.get_mut(..copy_length_index) else {
        *buffer_length_output = copy_length;
        return STATUS_BUFFER_TOO_SMALL;
    };

    match plan {
        SelfRelativeSecurityDescriptorPlan::Absolute {
            descriptor,
            owner_component,
            group_component,
            sacl_component,
            dacl_component,
            ..
        } => {
            let mut next_component_offset = SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH;
            let owner_offset = copy_absolute_security_descriptor_component(
                destination_prefix,
                &mut next_component_offset,
                owner_component,
            );
            let group_offset = copy_absolute_security_descriptor_component(
                destination_prefix,
                &mut next_component_offset,
                group_component,
            );
            let sacl_offset = copy_absolute_security_descriptor_component(
                destination_prefix,
                &mut next_component_offset,
                sacl_component,
            );
            let dacl_offset = copy_absolute_security_descriptor_component(
                destination_prefix,
                &mut next_component_offset,
                dacl_component,
            );
            write_relative_security_descriptor_header(
                destination_prefix,
                SecurityDescriptorRelative {
                    revision: descriptor.revision,
                    sbz1: descriptor.sbz1,
                    control: descriptor.control | SE_SELF_RELATIVE,
                    owner_offset,
                    group_offset,
                    sacl_offset,
                    dacl_offset,
                },
            );
        }
        SelfRelativeSecurityDescriptorPlan::Relative {
            descriptor_bytes,
            required_length,
        } => {
            let source_prefix = &descriptor_bytes[..nt_length_to_usize(required_length)];
            destination_prefix.copy_from_slice(source_prefix);
        }
    }
    STATUS_SUCCESS
}

/// Converts an absolute descriptor to self-relative form.
///
/// Matches Wine's `RtlAbsoluteToSelfRelativeSD`: when [`SE_SELF_RELATIVE`] is set in
/// `absolute_descriptor.control`, returns [`STATUS_BAD_DESCRIPTOR_FORMAT`] before checking the
/// output arguments. Otherwise, conversion and size-query behavior are delegated to
/// [`rtl_make_self_relative_security_descriptor`]. The required safe descriptor value cannot
/// represent a null source pointer.
///
/// # Status
/// Returns [`STATUS_SUCCESS`], [`STATUS_BAD_DESCRIPTOR_FORMAT`], [`STATUS_BUFFER_TOO_SMALL`],
/// [`STATUS_INVALID_PARAMETER`], or [`STATUS_INVALID_SECURITY_DESCR`].
#[must_use]
pub fn rtl_absolute_to_self_relative_security_descriptor(
    absolute_descriptor: AbsoluteSecurityDescriptorData<'_>,
    destination_output: Option<&mut [u8]>,
    buffer_length: Option<&mut u32>,
) -> NtStatus {
    if absolute_descriptor.control & SE_SELF_RELATIVE != 0 {
        return STATUS_BAD_DESCRIPTOR_FORMAT;
    }

    rtl_make_self_relative_security_descriptor(
        Some(SelfRelativeSecurityDescriptorSource::Absolute(
            absolute_descriptor,
        )),
        destination_output,
        buffer_length,
    )
}

/// Returns the byte length Wine calculates for a security descriptor.
///
/// `None` returns `Ok(0)`, matching Wine's null-descriptor behavior. Absolute descriptors start
/// with the target ABI size of [`SecurityDescriptor`], count owner and group SIDs when supplied,
/// and count each ACL only when its PRESENT control bit is set. Relative descriptors start with
/// the 20-byte relative header and count components according to their offsets and control bits.
/// Neither layout validates the revision byte, matching Wine. The absolute safe view cannot
/// represent a serialized relative header; set its `SE_SELF_RELATIVE`
/// bit only through [`SecurityDescriptorLengthSource::Relative`].
///
/// The slice-backed model reports [`STATUS_INVALID_SECURITY_DESCR`] for truncated or malformed
/// backing instead of reading outside the supplied storage. Wine assumes valid component pointers
/// and offsets and can fault when they are not readable.
///
/// # Errors
/// Returns [`STATUS_INVALID_SECURITY_DESCR`] if the safe backing is malformed or truncated.
pub fn rtl_length_security_descriptor(
    source: Option<SecurityDescriptorLengthSource<'_>>,
) -> Result<u32, NtStatus> {
    let Some(source_value) = source else {
        return Ok(0);
    };

    match source_value {
        SecurityDescriptorLengthSource::Absolute(absolute_descriptor) => {
            absolute_security_descriptor_length(absolute_descriptor)
        }
        SecurityDescriptorLengthSource::Relative(descriptor_bytes) => {
            let plan = relative_security_descriptor_plan(descriptor_bytes)?;
            Ok(plan.required_length())
        }
    }
}

fn absolute_security_descriptor_length(
    absolute_descriptor: AbsoluteSecurityDescriptorData<'_>,
) -> Result<u32, NtStatus> {
    if absolute_descriptor.control & SE_SELF_RELATIVE != 0 {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }

    let owner_component = match absolute_descriptor.owner {
        Some(owner_bytes) => Some(security_descriptor_sid_component(owner_bytes)?),
        None => None,
    };
    let group_component = match absolute_descriptor.group {
        Some(group_bytes) => Some(security_descriptor_sid_component(group_bytes)?),
        None => None,
    };
    let sacl_component = if absolute_descriptor.control & SE_SACL_PRESENT != 0 {
        match absolute_descriptor.sacl {
            Some(sacl_bytes) => Some(security_descriptor_acl_component(sacl_bytes)?),
            None => None,
        }
    } else {
        None
    };
    let dacl_component = if absolute_descriptor.control & SE_DACL_PRESENT != 0 {
        match absolute_descriptor.dacl {
            Some(dacl_bytes) => Some(security_descriptor_acl_component(dacl_bytes)?),
            None => None,
        }
    } else {
        None
    };

    // The native absolute header is 20 bytes on 32-bit and 40 bytes on 64-bit targets.
    let mut required_length = std::mem::size_of::<SecurityDescriptor>() as u32;
    if let Some(owner_data) = owner_component {
        required_length += owner_data.length;
    }
    if let Some(group_data) = group_component {
        required_length += group_data.length;
    }
    if let Some(sacl_data) = sacl_component {
        required_length += sacl_data.length;
    }
    if let Some(dacl_data) = dacl_component {
        required_length += dacl_data.length;
    }

    Ok(required_length)
}

/// Converts a serialized self-relative descriptor into a safe absolute descriptor view.
///
/// Matches Wine's `RtlSelfRelativeToAbsoluteSD`: the source must have `SE_SELF_RELATIVE`, all five
/// size outputs must be supplied, and each active component is copied into its corresponding
/// caller-provided buffer. If any capacity or backing slice is too short, every undersized size is
/// updated and the descriptor and component buffers remain unchanged. On success, the descriptor
/// borrows only the copied prefixes of those buffers, clears `SE_SELF_RELATIVE`, preserves all
/// other control bits, and leaves the destination `sbz1` value unchanged as Wine does. An absent
/// component buffer is treated as zero capacity; a zero-length active ACL can still yield a null
/// output component pointer when no buffer is supplied.
///
/// This safe model returns [`STATUS_INVALID_SECURITY_DESCR`] for truncated source backing. It
/// returns [`STATUS_INVALID_PARAMETER`] for absent required pointers or a source without
/// `SE_SELF_RELATIVE`; Wine assumes descriptor and component pointers are readable.
///
/// # Status
/// Returns [`STATUS_SUCCESS`], [`STATUS_BUFFER_TOO_SMALL`], [`STATUS_INVALID_PARAMETER`], or
/// [`STATUS_INVALID_SECURITY_DESCR`].
#[must_use]
pub fn rtl_self_relative_to_absolute_security_descriptor<'buffers, 'outputs>(
    source: Option<&[u8]>,
    absolute_descriptor_output: Option<&'outputs mut AbsoluteSecurityDescriptorData<'buffers>>,
    absolute_descriptor_length: Option<&'outputs mut u32>,
    dacl_buffers: SecurityDescriptorOutputBuffer<'buffers, 'outputs>,
    sacl_buffers: SecurityDescriptorOutputBuffer<'buffers, 'outputs>,
    owner_buffers: SecurityDescriptorOutputBuffer<'buffers, 'outputs>,
    group_buffers: SecurityDescriptorOutputBuffer<'buffers, 'outputs>,
) -> NtStatus {
    let SecurityDescriptorOutputBuffer {
        buffer: dacl_output,
        length: dacl_length,
    } = dacl_buffers;
    let SecurityDescriptorOutputBuffer {
        buffer: sacl_output,
        length: sacl_length,
    } = sacl_buffers;
    let SecurityDescriptorOutputBuffer {
        buffer: owner_output,
        length: owner_length,
    } = owner_buffers;
    let SecurityDescriptorOutputBuffer {
        buffer: group_output,
        length: group_length,
    } = group_buffers;

    let Some(source_bytes) = source else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(absolute_descriptor_length_output) = absolute_descriptor_length else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(dacl_length_output) = dacl_length else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(sacl_length_output) = sacl_length else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(owner_length_output) = owner_length else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(group_length_output) = group_length else {
        return STATUS_INVALID_PARAMETER;
    };

    let relative_header = match relative_security_descriptor_header(source_bytes) {
        Ok(header) => header,
        Err(status) => return status,
    };
    if relative_header.control & SE_SELF_RELATIVE == 0 {
        return STATUS_INVALID_PARAMETER;
    }

    let owner_component = match relative_security_descriptor_sid_component(
        source_bytes,
        relative_header.owner_offset,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let group_component = match relative_security_descriptor_sid_component(
        source_bytes,
        relative_header.group_offset,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let sacl_component = if relative_header.control & SE_SACL_PRESENT != 0 {
        match relative_security_descriptor_acl_component(source_bytes, relative_header.sacl_offset)
        {
            Ok(component) => component,
            Err(status) => return status,
        }
    } else {
        None
    };
    let dacl_component = if relative_header.control & SE_DACL_PRESENT != 0 {
        match relative_security_descriptor_acl_component(source_bytes, relative_header.dacl_offset)
        {
            Ok(component) => component,
            Err(status) => return status,
        }
    } else {
        None
    };

    let absolute_descriptor_required = std::mem::size_of::<SecurityDescriptor>() as u32;
    let mut buffer_too_small = false;
    if *absolute_descriptor_length_output < absolute_descriptor_required {
        *absolute_descriptor_length_output = absolute_descriptor_required;
        buffer_too_small = true;
    }
    if let Some(dacl_data) = dacl_component {
        let dacl_output_is_short = match dacl_output.as_ref() {
            Some(output_buffer) => output_buffer.len() < nt_length_to_usize(dacl_data.length),
            None => dacl_data.length != 0,
        };
        if *dacl_length_output < dacl_data.length || dacl_output_is_short {
            *dacl_length_output = dacl_data.length;
            buffer_too_small = true;
        }
    }
    if let Some(sacl_data) = sacl_component {
        let sacl_output_is_short = match sacl_output.as_ref() {
            Some(output_buffer) => output_buffer.len() < nt_length_to_usize(sacl_data.length),
            None => sacl_data.length != 0,
        };
        if *sacl_length_output < sacl_data.length || sacl_output_is_short {
            *sacl_length_output = sacl_data.length;
            buffer_too_small = true;
        }
    }
    if let Some(owner_data) = owner_component {
        let owner_output_is_short = match owner_output.as_ref() {
            Some(output_buffer) => output_buffer.len() < nt_length_to_usize(owner_data.length),
            None => owner_data.length != 0,
        };
        if *owner_length_output < owner_data.length || owner_output_is_short {
            *owner_length_output = owner_data.length;
            buffer_too_small = true;
        }
    }
    if let Some(group_data) = group_component {
        let group_output_is_short = match group_output.as_ref() {
            Some(output_buffer) => output_buffer.len() < nt_length_to_usize(group_data.length),
            None => group_data.length != 0,
        };
        if *group_length_output < group_data.length || group_output_is_short {
            *group_length_output = group_data.length;
            buffer_too_small = true;
        }
    }
    if buffer_too_small {
        return STATUS_BUFFER_TOO_SMALL;
    }

    let Some(absolute_output) = absolute_descriptor_output else {
        return STATUS_INVALID_PARAMETER;
    };
    let output_sbz1 = absolute_output.sbz1;
    let sacl_output_bytes = match (sacl_component, sacl_output) {
        (Some(sacl_data), Some(sacl_buffer)) => Some(copy_security_descriptor_component_to_buffer(
            sacl_data,
            sacl_buffer,
        )),
        _ => None,
    };
    let dacl_output_bytes = match (dacl_component, dacl_output) {
        (Some(dacl_data), Some(dacl_buffer)) => Some(copy_security_descriptor_component_to_buffer(
            dacl_data,
            dacl_buffer,
        )),
        _ => None,
    };
    let owner_output_bytes = match (owner_component, owner_output) {
        (Some(owner_data), Some(owner_buffer)) => Some(
            copy_security_descriptor_component_to_buffer(owner_data, owner_buffer),
        ),
        _ => None,
    };
    let group_output_bytes = match (group_component, group_output) {
        (Some(group_data), Some(group_buffer)) => Some(
            copy_security_descriptor_component_to_buffer(group_data, group_buffer),
        ),
        _ => None,
    };

    *absolute_output = AbsoluteSecurityDescriptorData {
        revision: relative_header.revision,
        sbz1: output_sbz1,
        control: relative_header.control & !SE_SELF_RELATIVE,
        owner: owner_output_bytes,
        group: group_output_bytes,
        sacl: sacl_output_bytes,
        dacl: dacl_output_bytes,
    };
    STATUS_SUCCESS
}

/// Copies an absolute or self-relative descriptor into safe caller-owned storage.
///
/// Source and destination formats must match. Absolute results own copied SIDs and present ACLs;
/// non-present ACL pointers are represented as borrowed slices. A self-relative copy preserves its
/// offsets and copies only the 20-byte header and referenced components, leaving gaps and trailing
/// storage unchanged. The relative destination must reach the end of the highest referenced
/// component; no re-packing is performed.
///
/// Missing source or destination storage and format mismatches return [`STATUS_INVALID_PARAMETER`].
/// An unsupported revision returns [`STATUS_UNKNOWN_REVISION`]. Malformed or truncated component
/// backing returns [`STATUS_INVALID_SECURITY_DESCR`], a short relative destination returns
/// [`STATUS_BUFFER_TOO_SMALL`], and failed absolute-output allocation returns [`STATUS_NO_MEMORY`].
/// All failures leave destination data unchanged. Wine assumes readable pointers and does not
/// report destination length or allocation failures; these statuses are safe-model adaptations.
///
/// # Status
/// Returns [`STATUS_SUCCESS`], [`STATUS_INVALID_PARAMETER`], [`STATUS_UNKNOWN_REVISION`],
/// [`STATUS_INVALID_SECURITY_DESCR`], [`STATUS_BUFFER_TOO_SMALL`], or [`STATUS_NO_MEMORY`].
#[must_use]
pub fn rtl_copy_security_descriptor<'source, 'destination>(
    source: Option<SecurityDescriptorCopySource<'source>>,
    destination: Option<SecurityDescriptorCopyDestination<'source, 'destination>>,
) -> NtStatus {
    let Some(source_value) = source else {
        return STATUS_INVALID_PARAMETER;
    };

    match source_value {
        SecurityDescriptorCopySource::Absolute(absolute_descriptor) => {
            copy_absolute_security_descriptor(absolute_descriptor, destination)
        }
        SecurityDescriptorCopySource::Relative(relative_descriptor_bytes) => {
            copy_relative_security_descriptor(relative_descriptor_bytes, destination)
        }
    }
}

fn copy_absolute_security_descriptor<'source, 'destination>(
    source: AbsoluteSecurityDescriptorData<'source>,
    destination: Option<SecurityDescriptorCopyDestination<'source, 'destination>>,
) -> NtStatus {
    if source.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    if source.control & SE_SELF_RELATIVE != 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }
    let Some(SecurityDescriptorCopyDestination::Absolute(absolute_destination)) = destination
    else {
        return STATUS_INVALID_PARAMETER;
    };

    let owner = match copy_absolute_security_descriptor_sid(source.owner) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let group = match copy_absolute_security_descriptor_sid(source.group) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let sacl = match copy_absolute_security_descriptor_acl(
        source.sacl,
        source.control & SE_SACL_PRESENT != 0,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let dacl = match copy_absolute_security_descriptor_acl(
        source.dacl,
        source.control & SE_DACL_PRESENT != 0,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };

    *absolute_destination = CopiedAbsoluteSecurityDescriptor {
        revision: source.revision,
        sbz1: source.sbz1,
        control: source.control,
        owner,
        group,
        sacl,
        dacl,
    };
    STATUS_SUCCESS
}

fn copy_relative_security_descriptor<'source, 'destination>(
    source_bytes: &'source [u8],
    destination: Option<SecurityDescriptorCopyDestination<'source, 'destination>>,
) -> NtStatus {
    let relative_header = match relative_security_descriptor_header(source_bytes) {
        Ok(header) => header,
        Err(status) => return status,
    };
    if relative_header.control & SE_SELF_RELATIVE == 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }
    if relative_header.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    let Some(SecurityDescriptorCopyDestination::Relative(relative_destination)) = destination
    else {
        return STATUS_INVALID_PARAMETER;
    };

    let owner_component = match relative_security_descriptor_copy_sid_component(
        source_bytes,
        relative_header.owner_offset,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let group_component = match relative_security_descriptor_copy_sid_component(
        source_bytes,
        relative_header.group_offset,
    ) {
        Ok(component) => component,
        Err(status) => return status,
    };
    let sacl_component = if relative_header.control & SE_SACL_PRESENT != 0 {
        match relative_security_descriptor_copy_acl_component(
            source_bytes,
            relative_header.sacl_offset,
        ) {
            Ok(component) => component,
            Err(status) => return status,
        }
    } else {
        None
    };
    let dacl_component = if relative_header.control & SE_DACL_PRESENT != 0 {
        match relative_security_descriptor_copy_acl_component(
            source_bytes,
            relative_header.dacl_offset,
        ) {
            Ok(component) => component,
            Err(status) => return status,
        }
    } else {
        None
    };

    let mut required_destination_length =
        nt_length_to_usize(SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH);
    for copy_component in [
        owner_component,
        group_component,
        sacl_component,
        dacl_component,
    ]
    .into_iter()
    .flatten()
    {
        required_destination_length = required_destination_length.max(copy_component.end);
    }
    if relative_destination.len() < required_destination_length {
        return STATUS_BUFFER_TOO_SMALL;
    }

    let header_length = nt_length_to_usize(SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH);
    relative_destination[..header_length].copy_from_slice(&source_bytes[..header_length]);
    copy_relative_security_descriptor_component(relative_destination, owner_component);
    copy_relative_security_descriptor_component(relative_destination, group_component);
    copy_relative_security_descriptor_component(relative_destination, sacl_component);
    copy_relative_security_descriptor_component(relative_destination, dacl_component);
    STATUS_SUCCESS
}

fn copy_absolute_security_descriptor_sid(
    sid_bytes: Option<&[u8]>,
) -> Result<Option<Vec<u8>>, NtStatus> {
    let Some(sid_bytes) = sid_bytes else {
        return Ok(None);
    };
    let sid_component = security_descriptor_sid_component(sid_bytes)?;
    let sid_prefix = security_descriptor_component_bytes(sid_component)?;
    if !rtl_valid_sid(sid_prefix) {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    copy_security_descriptor_component_bytes(sid_prefix).map(Some)
}

fn copy_absolute_security_descriptor_acl<'a>(
    acl_bytes: Option<&'a [u8]>,
    is_present: bool,
) -> Result<Option<Cow<'a, [u8]>>, NtStatus> {
    let Some(acl_bytes) = acl_bytes else {
        return Ok(None);
    };
    if !is_present {
        return Ok(Some(Cow::Borrowed(acl_bytes)));
    }

    let acl_component = security_descriptor_acl_component(acl_bytes)?;
    let acl_prefix = security_descriptor_component_bytes(acl_component)?;
    if !rtl_valid_acl(acl_prefix) {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    copy_security_descriptor_component_bytes(acl_prefix)
        .map(Cow::Owned)
        .map(Some)
}

fn relative_security_descriptor_copy_sid_component<'a>(
    source_bytes: &'a [u8],
    component_offset: u32,
) -> Result<Option<RelativeSecurityDescriptorCopyComponent<'a>>, NtStatus> {
    let sid_component =
        match relative_security_descriptor_sid_component(source_bytes, component_offset)? {
            Some(component) => component,
            None => return Ok(None),
        };
    let sid_prefix = security_descriptor_component_bytes(sid_component)?;
    if !rtl_valid_sid(sid_prefix) {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    relative_security_descriptor_copy_span(component_offset, sid_prefix).map(Some)
}

fn relative_security_descriptor_copy_acl_component<'a>(
    source_bytes: &'a [u8],
    component_offset: u32,
) -> Result<Option<RelativeSecurityDescriptorCopyComponent<'a>>, NtStatus> {
    let acl_component =
        match relative_security_descriptor_acl_component(source_bytes, component_offset)? {
            Some(component) => component,
            None => return Ok(None),
        };
    let acl_prefix = security_descriptor_component_bytes(acl_component)?;
    if !rtl_valid_acl(acl_prefix) {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    relative_security_descriptor_copy_span(component_offset, acl_prefix).map(Some)
}

fn relative_security_descriptor_copy_span<'a>(
    component_offset: u32,
    component_bytes: &'a [u8],
) -> Result<RelativeSecurityDescriptorCopyComponent<'a>, NtStatus> {
    let component_start = nt_length_to_usize(component_offset);
    let Some(component_end) = component_start.checked_add(component_bytes.len()) else {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    };
    Ok(RelativeSecurityDescriptorCopyComponent {
        start: component_start,
        end: component_end,
        bytes: component_bytes,
    })
}

fn copy_relative_security_descriptor_component(
    destination: &mut [u8],
    component: Option<RelativeSecurityDescriptorCopyComponent<'_>>,
) {
    if let Some(copy_component) = component {
        destination[copy_component.start..copy_component.end].copy_from_slice(copy_component.bytes);
    }
}

fn security_descriptor_component_bytes<'a>(
    component: SecurityDescriptorComponentData<'a>,
) -> Result<&'a [u8], NtStatus> {
    component
        .bytes
        .get(..nt_length_to_usize(component.length))
        .ok_or(STATUS_INVALID_SECURITY_DESCR)
}

fn copy_security_descriptor_component_bytes(component_bytes: &[u8]) -> Result<Vec<u8>, NtStatus> {
    let mut copied_bytes = Vec::new();
    if copied_bytes
        .try_reserve_exact(component_bytes.len())
        .is_err()
    {
        return Err(STATUS_NO_MEMORY);
    }
    copied_bytes.extend_from_slice(component_bytes);
    Ok(copied_bytes)
}

#[derive(Debug, Clone, Copy)]
struct RelativeSecurityDescriptorCopyComponent<'a> {
    start: usize,
    end: usize,
    bytes: &'a [u8],
}

fn copy_security_descriptor_component_to_buffer<'a>(
    component: SecurityDescriptorComponentData<'_>,
    destination: &'a mut [u8],
) -> &'a [u8] {
    let component_length = nt_length_to_usize(component.length);
    destination[..component_length].copy_from_slice(&component.bytes[..component_length]);
    &destination[..component_length]
}

fn self_relative_security_descriptor_plan<'a>(
    source: SelfRelativeSecurityDescriptorSource<'a>,
) -> Result<SelfRelativeSecurityDescriptorPlan<'a>, NtStatus> {
    match source {
        SelfRelativeSecurityDescriptorSource::Absolute(descriptor) => {
            absolute_security_descriptor_plan(descriptor)
        }
        SelfRelativeSecurityDescriptorSource::Relative(descriptor_bytes) => {
            relative_security_descriptor_plan(descriptor_bytes)
        }
    }
}

fn absolute_security_descriptor_plan<'a>(
    descriptor: AbsoluteSecurityDescriptorData<'a>,
) -> Result<SelfRelativeSecurityDescriptorPlan<'a>, NtStatus> {
    if descriptor.control & SE_SELF_RELATIVE != 0 {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }

    let owner_component = match descriptor.owner {
        Some(owner_bytes) => Some(security_descriptor_sid_component(owner_bytes)?),
        None => None,
    };
    let group_component = match descriptor.group {
        Some(group_bytes) => Some(security_descriptor_sid_component(group_bytes)?),
        None => None,
    };
    let sacl_component = match descriptor.sacl {
        Some(sacl_bytes) => Some(security_descriptor_acl_component(sacl_bytes)?),
        None => None,
    };
    let dacl_component = match descriptor.dacl {
        Some(dacl_bytes) => Some(security_descriptor_acl_component(dacl_bytes)?),
        None => None,
    };

    // SID counts are u8 and ACL sizes are u16, so these component lengths fit in ULONG.
    let mut required_length = SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH;
    let mut copy_length = SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH;
    if let Some(owner_data) = owner_component {
        required_length += owner_data.length;
        copy_length += owner_data.length;
    }
    if let Some(group_data) = group_component {
        required_length += group_data.length;
        copy_length += group_data.length;
    }
    if let Some(sacl_data) = sacl_component {
        copy_length += sacl_data.length;
        if descriptor.control & SE_SACL_PRESENT != 0 {
            required_length += sacl_data.length;
        }
    }
    if let Some(dacl_data) = dacl_component {
        copy_length += dacl_data.length;
        if descriptor.control & SE_DACL_PRESENT != 0 {
            required_length += dacl_data.length;
        }
    }

    Ok(SelfRelativeSecurityDescriptorPlan::Absolute {
        descriptor,
        owner_component,
        group_component,
        sacl_component,
        dacl_component,
        required_length,
        copy_length,
    })
}

fn relative_security_descriptor_plan<'a>(
    descriptor_bytes: &'a [u8],
) -> Result<SelfRelativeSecurityDescriptorPlan<'a>, NtStatus> {
    let relative_header = relative_security_descriptor_header(descriptor_bytes)?;
    if relative_header.control & SE_SELF_RELATIVE == 0 {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }

    let owner_component =
        relative_security_descriptor_sid_component(descriptor_bytes, relative_header.owner_offset)?;
    let group_component =
        relative_security_descriptor_sid_component(descriptor_bytes, relative_header.group_offset)?;
    let sacl_component = if relative_header.control & SE_SACL_PRESENT != 0 {
        relative_security_descriptor_acl_component(descriptor_bytes, relative_header.sacl_offset)?
    } else {
        None
    };
    let dacl_component = if relative_header.control & SE_DACL_PRESENT != 0 {
        relative_security_descriptor_acl_component(descriptor_bytes, relative_header.dacl_offset)?
    } else {
        None
    };

    let mut required_length = SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH;
    if let Some(owner_data) = owner_component {
        required_length += owner_data.length;
    }
    if let Some(group_data) = group_component {
        required_length += group_data.length;
    }
    if let Some(sacl_data) = sacl_component {
        required_length += sacl_data.length;
    }
    if let Some(dacl_data) = dacl_component {
        required_length += dacl_data.length;
    }
    if descriptor_bytes
        .get(..nt_length_to_usize(required_length))
        .is_none()
    {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }

    Ok(SelfRelativeSecurityDescriptorPlan::Relative {
        descriptor_bytes,
        required_length,
    })
}

fn security_descriptor_sid_component(
    sid_bytes: &[u8],
) -> Result<SecurityDescriptorComponentData<'_>, NtStatus> {
    let sid_length = match rtl_length_sid(sid_bytes) {
        Ok(sid_length) => sid_length,
        Err(_) => return Err(STATUS_INVALID_SECURITY_DESCR),
    };
    if sid_bytes.get(..nt_length_to_usize(sid_length)).is_none() {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    Ok(SecurityDescriptorComponentData {
        bytes: sid_bytes,
        length: sid_length,
    })
}

fn security_descriptor_acl_component(
    acl_bytes: &[u8],
) -> Result<SecurityDescriptorComponentData<'_>, NtStatus> {
    let Some(size_field) = acl_bytes.get(2..4) else {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    };
    let acl_size = u16::from_le_bytes([size_field[0], size_field[1]]);
    if acl_bytes.get(..usize::from(acl_size)).is_none() {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    }
    Ok(SecurityDescriptorComponentData {
        bytes: acl_bytes,
        length: u32::from(acl_size),
    })
}

fn relative_security_descriptor_sid_component<'a>(
    descriptor_bytes: &'a [u8],
    component_offset: u32,
) -> Result<Option<SecurityDescriptorComponentData<'a>>, NtStatus> {
    if component_offset == 0 {
        return Ok(None);
    }
    // Windows' 32-bit minimum pointer width makes NT ULONG offsets lossless for slice indexing.
    let component_start = nt_length_to_usize(component_offset);
    let Some(component_bytes) = descriptor_bytes.get(component_start..) else {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    };
    security_descriptor_sid_component(component_bytes).map(Some)
}

fn relative_security_descriptor_acl_component<'a>(
    descriptor_bytes: &'a [u8],
    component_offset: u32,
) -> Result<Option<SecurityDescriptorComponentData<'a>>, NtStatus> {
    if component_offset == 0 {
        return Ok(None);
    }
    let component_start = nt_length_to_usize(component_offset);
    let Some(component_bytes) = descriptor_bytes.get(component_start..) else {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    };
    security_descriptor_acl_component(component_bytes).map(Some)
}

fn relative_security_descriptor_header(
    descriptor_bytes: &[u8],
) -> Result<SecurityDescriptorRelative, NtStatus> {
    let Some(header_bytes) =
        descriptor_bytes.get(..nt_length_to_usize(SECURITY_DESCRIPTOR_RELATIVE_HEADER_LENGTH))
    else {
        return Err(STATUS_INVALID_SECURITY_DESCR);
    };
    Ok(SecurityDescriptorRelative {
        revision: header_bytes[0],
        sbz1: header_bytes[1],
        control: u16::from_le_bytes([header_bytes[2], header_bytes[3]]),
        owner_offset: u32::from_le_bytes([
            header_bytes[4],
            header_bytes[5],
            header_bytes[6],
            header_bytes[7],
        ]),
        group_offset: u32::from_le_bytes([
            header_bytes[8],
            header_bytes[9],
            header_bytes[10],
            header_bytes[11],
        ]),
        sacl_offset: u32::from_le_bytes([
            header_bytes[12],
            header_bytes[13],
            header_bytes[14],
            header_bytes[15],
        ]),
        dacl_offset: u32::from_le_bytes([
            header_bytes[16],
            header_bytes[17],
            header_bytes[18],
            header_bytes[19],
        ]),
    })
}

fn copy_absolute_security_descriptor_component(
    destination: &mut [u8],
    next_component_offset: &mut u32,
    component_data: Option<SecurityDescriptorComponentData<'_>>,
) -> u32 {
    match component_data {
        Some(component) => {
            let component_offset = *next_component_offset;
            let component_start = nt_length_to_usize(component_offset);
            let component_length = nt_length_to_usize(component.length);
            let component_end = component_start + component_length;
            destination[component_start..component_end]
                .copy_from_slice(&component.bytes[..component_length]);
            *next_component_offset += component.length;
            component_offset
        }
        None => 0,
    }
}

fn write_relative_security_descriptor_header(
    destination: &mut [u8],
    descriptor: SecurityDescriptorRelative,
) {
    destination[0] = descriptor.revision;
    destination[1] = descriptor.sbz1;
    destination[2..4].copy_from_slice(&descriptor.control.to_le_bytes());
    destination[4..8].copy_from_slice(&descriptor.owner_offset.to_le_bytes());
    destination[8..12].copy_from_slice(&descriptor.group_offset.to_le_bytes());
    destination[12..16].copy_from_slice(&descriptor.sacl_offset.to_le_bytes());
    destination[16..20].copy_from_slice(&descriptor.dacl_offset.to_le_bytes());
}

fn nt_length_to_usize(length: u32) -> usize {
    // Windows targets have at least 32-bit pointers, so NT ULONG values widen losslessly.
    length as usize
}

/// Returns the descriptor's control flags and revision, as Wine does.
///
/// Accepts either absolute or self-relative storage. `revision_output` is
/// always written first. If the descriptor revision is unsupported, the
/// function returns [`STATUS_UNKNOWN_REVISION`] and leaves `control_output`
/// unchanged.
#[must_use]
pub fn rtl_get_control_security_descriptor(
    descriptor: SecurityDescriptorView<'_>,
    control_output: &mut u16,
    revision_output: &mut u32,
) -> NtStatus {
    let (descriptor_revision, descriptor_control) = match descriptor {
        SecurityDescriptorView::Absolute(absolute_descriptor) => {
            (absolute_descriptor.revision, absolute_descriptor.control)
        }
        SecurityDescriptorView::Relative(relative_descriptor) => {
            (relative_descriptor.revision, relative_descriptor.control)
        }
    };
    *revision_output = u32::from(descriptor_revision);
    if descriptor_revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    *control_output = descriptor_control;
    STATUS_SUCCESS
}

/// Returns the RM-control byte when [`SE_RM_CONTROL_VALID`] is set.
///
/// Models `RtlGetSecurityDescriptorRMControl`: a missing validity bit returns
/// `false` and writes zero to a present output. Descriptor revisions are not
/// checked because the operation only uses the common descriptor header. Wine
/// 11.22 marks this export as a stub, so this behavior follows the native
/// descriptor contract rather than a Wine implementation. The safe model treats
/// a null descriptor or output as failure without writing.
#[must_use]
pub fn rtl_get_security_descriptor_rm_control(
    descriptor: Option<SecurityDescriptorView<'_>>,
    rm_control_output: Option<&mut u8>,
) -> bool {
    let Some(security_descriptor_view) = descriptor else {
        return false;
    };
    let Some(rm_control_result) = rm_control_output else {
        return false;
    };

    let (rm_control, control_flags) = match security_descriptor_view {
        SecurityDescriptorView::Absolute(absolute_descriptor) => {
            (absolute_descriptor.sbz1, absolute_descriptor.control)
        }
        SecurityDescriptorView::Relative(relative_descriptor) => {
            (relative_descriptor.sbz1, relative_descriptor.control)
        }
    };

    if control_flags & SE_RM_CONTROL_VALID == 0 {
        *rm_control_result = 0;
        return false;
    }

    *rm_control_result = rm_control;
    true
}

/// Sets or clears the descriptor's RM-control byte and validity bit.
///
/// Models `RtlSetSecurityDescriptorRMControl`: a present value is copied to
/// `sbz1` and sets [`SE_RM_CONTROL_VALID`], including when the value is zero. A
/// null value clears the validity bit and zeroes `sbz1`. Other control bits and
/// the descriptor revision are left unchanged. Wine 11.22 marks this export as
/// a stub, so this behavior follows the native descriptor contract rather than
/// a Wine implementation. A null descriptor is safely ignored by this model.
pub fn rtl_set_security_descriptor_rm_control(
    descriptor: Option<SecurityDescriptorViewMut<'_>>,
    rm_control: Option<u8>,
) {
    let Some(security_descriptor_view) = descriptor else {
        return;
    };

    let (rm_control_byte, control_flags) = match security_descriptor_view {
        SecurityDescriptorViewMut::Absolute(absolute_descriptor) => (
            &mut absolute_descriptor.sbz1,
            &mut absolute_descriptor.control,
        ),
        SecurityDescriptorViewMut::Relative(relative_descriptor) => (
            &mut relative_descriptor.sbz1,
            &mut relative_descriptor.control,
        ),
    };

    if let Some(value) = rm_control {
        *rm_control_byte = value;
        *control_flags |= SE_RM_CONTROL_VALID;
    } else {
        *rm_control_byte = 0;
        *control_flags &= !SE_RM_CONTROL_VALID;
    }
}

const IMMUTABLE_SECURITY_DESCRIPTOR_CONTROL: u16 =
    0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x0010 | 0x0020 | SE_RM_CONTROL_VALID | SE_SELF_RELATIVE;

/// Sets or clears the selected mutable control bits in `descriptor`.
///
/// Matches Wine `RtlSetControlSecurityDescriptor`: if either mask contains an
/// immutable field, returns [`STATUS_INVALID_PARAMETER`] without changing the
/// descriptor. Bits in `control_bits_to_set` outside
/// `control_bits_of_interest` are ignored.
#[must_use]
pub fn rtl_set_control_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    control_bits_of_interest: u16,
    control_bits_to_set: u16,
) -> NtStatus {
    if (control_bits_of_interest | control_bits_to_set) & IMMUTABLE_SECURITY_DESCRIPTOR_CONTROL != 0
    {
        return STATUS_INVALID_PARAMETER;
    }
    descriptor.control |= control_bits_of_interest & control_bits_to_set;
    descriptor.control &= !(control_bits_of_interest & !control_bits_to_set);
    STATUS_SUCCESS
}

/// Sets the discretionary ACL in an absolute security descriptor.
///
/// Matches Wine `RtlSetDaclSecurityDescriptor`. A revision mismatch or
/// self-relative descriptor is rejected without mutation. When `dacl_present`
/// is false, Wine clears only [`SE_DACL_PRESENT`], leaving the stored ACL pointer
/// and defaulted bit unchanged.
#[must_use]
pub fn rtl_set_dacl_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    dacl_present: bool,
    dacl: Option<NonNull<c_void>>,
    dacl_defaulted: bool,
) -> NtStatus {
    if descriptor.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    if descriptor.control & SE_SELF_RELATIVE != 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }
    if !dacl_present {
        descriptor.control &= !SE_DACL_PRESENT;
        return STATUS_SUCCESS;
    }

    descriptor.control |= SE_DACL_PRESENT;
    descriptor.dacl = dacl;
    if dacl_defaulted {
        descriptor.control |= SE_DACL_DEFAULTED;
    } else {
        descriptor.control &= !SE_DACL_DEFAULTED;
    }
    STATUS_SUCCESS
}

/// Sets the owner SID pointer in an absolute security descriptor.
///
/// Matches Wine `RtlSetOwnerSecurityDescriptor`. An unsupported revision or a
/// self-relative descriptor is rejected without mutation. `None` represents a
/// null owner SID pointer.
#[must_use]
pub fn rtl_set_owner_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    owner: Option<NonNull<c_void>>,
    owner_defaulted: bool,
) -> NtStatus {
    if descriptor.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    if descriptor.control & SE_SELF_RELATIVE != 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }

    descriptor.owner = owner;
    if owner_defaulted {
        descriptor.control |= SE_OWNER_DEFAULTED;
    } else {
        descriptor.control &= !SE_OWNER_DEFAULTED;
    }
    STATUS_SUCCESS
}

/// Sets the primary group SID pointer in an absolute security descriptor.
///
/// Matches Wine `RtlSetGroupSecurityDescriptor`. An unsupported revision or a
/// self-relative descriptor is rejected without mutation. `None` represents a
/// null group SID pointer.
#[must_use]
pub fn rtl_set_group_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    group: Option<NonNull<c_void>>,
    group_defaulted: bool,
) -> NtStatus {
    if descriptor.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    if descriptor.control & SE_SELF_RELATIVE != 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }

    descriptor.group = group;
    if group_defaulted {
        descriptor.control |= SE_GROUP_DEFAULTED;
    } else {
        descriptor.control &= !SE_GROUP_DEFAULTED;
    }
    STATUS_SUCCESS
}

/// Sets the system ACL in an absolute security descriptor.
///
/// Matches Wine `RtlSetSaclSecurityDescriptor`. A revision mismatch or
/// self-relative descriptor is rejected without mutation. When `sacl_present`
/// is false, Wine clears only [`SE_SACL_PRESENT`], leaving the stored ACL pointer
/// and defaulted bit unchanged.
#[must_use]
pub fn rtl_set_sacl_security_descriptor(
    descriptor: &mut SecurityDescriptor,
    sacl_present: bool,
    sacl: Option<NonNull<c_void>>,
    sacl_defaulted: bool,
) -> NtStatus {
    if descriptor.revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }
    if descriptor.control & SE_SELF_RELATIVE != 0 {
        return STATUS_INVALID_SECURITY_DESCR;
    }
    if !sacl_present {
        descriptor.control &= !SE_SACL_PRESENT;
        return STATUS_SUCCESS;
    }

    descriptor.control |= SE_SACL_PRESENT;
    descriptor.sacl = sacl;
    if sacl_defaulted {
        descriptor.control |= SE_SACL_DEFAULTED;
    } else {
        descriptor.control &= !SE_SACL_DEFAULTED;
    }
    STATUS_SUCCESS
}

/// Returns the owner SID pointer and defaulted flag.
///
/// Matches Wine `RtlGetOwnerSecurityDescriptor`: the descriptor and both output
/// pointers must be present, but the revision is not validated. Output failure
/// returns [`STATUS_INVALID_PARAMETER`] without modifying either output. For a
/// self-relative view, the component is returned as an offset rather than a
/// dereferenceable pointer.
#[must_use]
pub fn rtl_get_owner_security_descriptor(
    descriptor: Option<SecurityDescriptorView<'_>>,
    owner_output: Option<&mut SecurityDescriptorComponent>,
    owner_defaulted_output: Option<&mut bool>,
) -> NtStatus {
    let Some(security_descriptor_view) = descriptor else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(owner_result) = owner_output else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(owner_defaulted_result) = owner_defaulted_output else {
        return STATUS_INVALID_PARAMETER;
    };

    let (owner_component, control_flags) = match security_descriptor_view {
        SecurityDescriptorView::Absolute(absolute_descriptor) => (
            SecurityDescriptorComponent::AbsolutePointer(absolute_descriptor.owner),
            absolute_descriptor.control,
        ),
        SecurityDescriptorView::Relative(relative_descriptor) => (
            SecurityDescriptorComponent::RelativeOffset(
                (relative_descriptor.owner_offset != 0).then_some(relative_descriptor.owner_offset),
            ),
            relative_descriptor.control,
        ),
    };
    *owner_defaulted_result = control_flags & SE_OWNER_DEFAULTED != 0;
    *owner_result = owner_component;
    STATUS_SUCCESS
}

/// Returns the primary group SID pointer and defaulted flag.
///
/// Matches Wine `RtlGetGroupSecurityDescriptor`: the descriptor and both output
/// pointers must be present, but the revision is not validated. Output failure
/// returns [`STATUS_INVALID_PARAMETER`] without modifying either output. For a
/// self-relative view, the component is returned as an offset rather than a
/// dereferenceable pointer.
#[must_use]
pub fn rtl_get_group_security_descriptor(
    descriptor: Option<SecurityDescriptorView<'_>>,
    group_output: Option<&mut SecurityDescriptorComponent>,
    group_defaulted_output: Option<&mut bool>,
) -> NtStatus {
    let Some(security_descriptor_view) = descriptor else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(group_result) = group_output else {
        return STATUS_INVALID_PARAMETER;
    };
    let Some(group_defaulted_result) = group_defaulted_output else {
        return STATUS_INVALID_PARAMETER;
    };

    let (group_component, control_flags) = match security_descriptor_view {
        SecurityDescriptorView::Absolute(absolute_descriptor) => (
            SecurityDescriptorComponent::AbsolutePointer(absolute_descriptor.group),
            absolute_descriptor.control,
        ),
        SecurityDescriptorView::Relative(relative_descriptor) => (
            SecurityDescriptorComponent::RelativeOffset(
                (relative_descriptor.group_offset != 0).then_some(relative_descriptor.group_offset),
            ),
            relative_descriptor.control,
        ),
    };
    *group_defaulted_result = control_flags & SE_GROUP_DEFAULTED != 0;
    *group_result = group_component;
    STATUS_SUCCESS
}

/// Returns the DACL presence flag, component pointer, and defaulted flag.
///
/// Matches Wine `RtlGetDaclSecurityDescriptor`: an unsupported revision returns
/// [`STATUS_UNKNOWN_REVISION`] without writing outputs. A valid descriptor with
/// no `DACL_PRESENT` bit writes false, a null component, and false. Rust output
/// references are required because Wine dereferences all three output pointers.
#[must_use]
pub fn rtl_get_dacl_security_descriptor(
    descriptor: SecurityDescriptorView<'_>,
    dacl_present_output: &mut bool,
    dacl_output: &mut SecurityDescriptorComponent,
    dacl_defaulted_output: &mut bool,
) -> NtStatus {
    let (revision, control_flags, dacl_component, null_component) = match descriptor {
        SecurityDescriptorView::Absolute(absolute_descriptor) => (
            absolute_descriptor.revision,
            absolute_descriptor.control,
            SecurityDescriptorComponent::AbsolutePointer(absolute_descriptor.dacl),
            SecurityDescriptorComponent::AbsolutePointer(None),
        ),
        SecurityDescriptorView::Relative(relative_descriptor) => (
            relative_descriptor.revision,
            relative_descriptor.control,
            SecurityDescriptorComponent::RelativeOffset(
                (relative_descriptor.dacl_offset != 0).then_some(relative_descriptor.dacl_offset),
            ),
            SecurityDescriptorComponent::RelativeOffset(None),
        ),
    };
    if revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }

    let dacl_present = control_flags & SE_DACL_PRESENT != 0;
    *dacl_present_output = dacl_present;
    *dacl_output = if dacl_present {
        dacl_component
    } else {
        null_component
    };
    *dacl_defaulted_output = dacl_present && control_flags & SE_DACL_DEFAULTED != 0;
    STATUS_SUCCESS
}

/// Returns the SACL presence flag, component pointer, and defaulted flag.
///
/// Matches Wine `RtlGetSaclSecurityDescriptor`: an unsupported revision returns
/// [`STATUS_UNKNOWN_REVISION`] without writing outputs. If no SACL is present,
/// Wine writes only the false presence flag and leaves the pointer and defaulted
/// outputs unchanged. Rust output references are required because Wine
/// dereferences all three output pointers.
#[must_use]
pub fn rtl_get_sacl_security_descriptor(
    descriptor: SecurityDescriptorView<'_>,
    sacl_present_output: &mut bool,
    sacl_output: &mut SecurityDescriptorComponent,
    sacl_defaulted_output: &mut bool,
) -> NtStatus {
    let (revision, control_flags, sacl_component) = match descriptor {
        SecurityDescriptorView::Absolute(absolute_descriptor) => (
            absolute_descriptor.revision,
            absolute_descriptor.control,
            SecurityDescriptorComponent::AbsolutePointer(absolute_descriptor.sacl),
        ),
        SecurityDescriptorView::Relative(relative_descriptor) => (
            relative_descriptor.revision,
            relative_descriptor.control,
            SecurityDescriptorComponent::RelativeOffset(
                (relative_descriptor.sacl_offset != 0).then_some(relative_descriptor.sacl_offset),
            ),
        ),
    };
    if revision != SECURITY_DESCRIPTOR_REVISION {
        return STATUS_UNKNOWN_REVISION;
    }

    let sacl_present = control_flags & SE_SACL_PRESENT != 0;
    *sacl_present_output = sacl_present;
    if sacl_present {
        *sacl_output = sacl_component;
        *sacl_defaulted_output = control_flags & SE_SACL_DEFAULTED != 0;
    }
    STATUS_SUCCESS
}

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

/// A LUID paired with its privilege attributes, as in `LUID_AND_ATTRIBUTES`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LuidAndAttributes {
    /// The locally unique identifier.
    pub luid: Luid,
    /// Flags describing the privilege.
    pub attributes: u32,
}

/// Slice-bound failure while copying a counted LUID array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LuidArrayCopyError {
    /// The source slice has fewer entries than the requested count.
    SourceTooShort { required: usize, available: usize },
    /// The destination slice has fewer entries than the requested count.
    DestinationTooShort { required: usize, available: usize },
}

impl fmt::Display for LuidArrayCopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceTooShort {
                required,
                available,
            } => write!(
                f,
                "LUID array source has {available} entries, needs {required}"
            ),
            Self::DestinationTooShort {
                required,
                available,
            } => write!(
                f,
                "LUID array destination has {available} entries, needs {required}"
            ),
        }
    }
}

impl std::error::Error for LuidArrayCopyError {}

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

/// Copies `count` `LUID_AND_ATTRIBUTES` entries from `source` into
/// `destination`, as `RtlCopyLuidAndAttributesArray` does.
///
/// # Errors
/// Returns `SourceTooShort` or `DestinationTooShort` if that slice has fewer
/// than `count` entries. The destination is unchanged on either error.
pub fn rtl_copy_luid_and_attributes_array(
    source: &[LuidAndAttributes],
    destination: &mut [LuidAndAttributes],
    count: usize,
) -> Result<(), LuidArrayCopyError> {
    let Some(source_prefix) = source.get(..count) else {
        return Err(LuidArrayCopyError::SourceTooShort {
            required: count,
            available: source.len(),
        });
    };
    let Some(destination_prefix) = destination.get_mut(..count) else {
        return Err(LuidArrayCopyError::DestinationTooShort {
            required: count,
            available: destination.len(),
        });
    };
    destination_prefix.copy_from_slice(source_prefix);
    Ok(())
}
