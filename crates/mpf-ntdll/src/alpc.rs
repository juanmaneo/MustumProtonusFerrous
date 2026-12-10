//! Safe model of the pure parts of Wine `dlls/ntdll/alpc.c`:
//! `AlpcGetHeaderSize`, `AlpcGetMessageAttribute` and
//! `AlpcInitializeMessageAttribute`. It also models the pre-server output
//! validation, flag check and default request of `NtAlpcCreatePort` in
//! `dlls/ntdll/unix/alpc.c`, and the five `NtAlpc*` calls that Wine leaves as
//! stubs.
//!
//! Port notes:
//! - `ALPC_MESSAGE_ATTRIBUTES` is a header of two `u32` fields,
//!   `AllocatedAttributes` then `ValidAttributes`, in native byte order. C
//!   writes it into a caller buffer, so here the buffer is a `&mut [u8]` and
//!   the header is its first eight bytes.
//! - Attribute data follows the header. The attribute with the highest bit is
//!   stored first, so the data of one attribute starts at the header size of
//!   the allocated attributes above it. [`message_attribute_offset`] returns
//!   that offset where C returns a pointer.
//! - The sizes are the x86_64 layouts. Each one was measured with `gcc -m64`
//!   against `include/winternl.h`.
//! - `NtAlpcCreatePort` has no port handle table here. [`create_port_request`]
//!   validates and clears its nullable `u64` output slot before returning the
//!   request that Wine sends to the server. A zero handle is the null value in
//!   `crate::object`.
//!
//! # Deviations
//!
//! - [`message_attribute_offset`] returns `None` for a block shorter than the
//!   header, where C would read past the end. It does not check that the
//!   returned offset fits in the block. The caller sizes the block with
//!   [`header_size`].
//! - [`initialize_message_attribute`] takes the buffer size from the slice
//!   length. A NULL buffer is [`MessageAttributeBuffer::Null`], which carries
//!   the size on its own.
//! - [`message_attribute_offset`] does not check `ValidAttributes`, as in Wine.
//!   Wine's `AlpcInitializeMessageAttribute` stores any flag bits, including
//!   bits that are not attributes. It does not reject any combination.
//! - The 32-bit layouts are not modelled. On i686 the attribute structs are
//!   smaller, for example `ALPC_SECURITY_ATTR` is 12 bytes.
//!
//! # Out of scope
//!
//! - The handle, the object name and the duplicate-name check of
//!   `NtAlpcCreatePort`. They need the wineserver object namespace
//!   (`server/alpc.c`, `create_named_object`).
//! - Messages: `ALPC_PORT_MESSAGE` and its `DataLength` and `TotalLength`
//!   16-bit limits. Wine's ntdll does not check them. The send path is a stub
//!   (see [`UnimplementedCall`]).
//! - The `ALPC_PORT_ATTRIBUTES` fields other than `Flags` and
//!   `MaxMessageLength`. Wine's ntdll copies them to the server without
//!   checking them.
//! - Connection, impersonation and section handling.
//! - The WOW64 structure conversion in `dlls/wow64/wow64_private.h`.
//! - `TRACE` and `FIXME` logging.

use std::fmt;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_VIOLATION, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_PARAMETER,
    STATUS_NOT_IMPLEMENTED,
};

/// `sizeof(ALPC_MESSAGE_ATTRIBUTES)`: two `u32` fields.
pub const MESSAGE_ATTRIBUTES_SIZE: usize = 8;

/// `ALPC_MESSAGE_ATTRIBUTE_ALL`. Only the bits in this mask are attributes.
pub const MESSAGE_ATTRIBUTE_ALL: u32 = 0xfe00_0000;

/// `sizeof(ALPC_PORT_ATTRIBUTES)` on x86_64, which includes the `Reserved`
/// field that exists only on win64.
pub const PORT_ATTRIBUTES_SIZE: usize = 72;

/// `max_msg_len` that `NtAlpcCreatePort` sends when no port attributes are
/// given (`unix/alpc.c` line 95).
const DEFAULT_MAX_MESSAGE_LENGTH: usize = 65535;

/// Port flag that `NtAlpcCreatePort` rejects with `STATUS_INVALID_PARAMETER`
/// (`unix/alpc.c` line 77).
const REJECTED_PORT_FLAG: u32 = 0x0010_0000;

/// An `ALPC_MESSAGE_*_ATTRIBUTE` bit. [`MessageAttribute::ALL`] lists them
/// from the highest bit down, which is the order their data is stored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageAttribute {
    /// `ALPC_MESSAGE_SECURITY_ATTRIBUTE`.
    Security,
    /// `ALPC_MESSAGE_VIEW_ATTRIBUTE`.
    View,
    /// `ALPC_MESSAGE_CONTEXT_ATTRIBUTE`.
    Context,
    /// `ALPC_MESSAGE_HANDLE_ATTRIBUTE`.
    Handle,
    /// `ALPC_MESSAGE_TOKEN_ATTRIBUTE`.
    Token,
    /// `ALPC_MESSAGE_DIRECT_ATTRIBUTE`.
    Direct,
    /// `ALPC_MESSAGE_WORK_ON_BEHALF_ATTRIBUTE`.
    WorkOnBehalf,
}

impl MessageAttribute {
    pub(crate) const ALL: [Self; 7] = [
        Self::Security,
        Self::View,
        Self::Context,
        Self::Handle,
        Self::Token,
        Self::Direct,
        Self::WorkOnBehalf,
    ];

    /// The attribute's bit in the flag word.
    #[must_use]
    pub const fn flag(self) -> u32 {
        match self {
            Self::Security => 0x8000_0000,
            Self::View => 0x4000_0000,
            Self::Context => 0x2000_0000,
            Self::Handle => 0x1000_0000,
            Self::Token => 0x0800_0000,
            Self::Direct => 0x0400_0000,
            Self::WorkOnBehalf => 0x0200_0000,
        }
    }

    /// The size of the attribute's data on x86_64.
    #[must_use]
    pub const fn size(self) -> usize {
        match self {
            // Flags, a QoS pointer and a handle
            Self::Security => 24,
            // Flags, a handle, a base pointer and a size
            Self::View => 32,
            // Two pointers, then Sequence, MessageId and CallbackId, padded to 8
            Self::Context => 32,
            // Flags, a handle, ObjectType and DesiredAccess
            Self::Handle => 24,
            // Three 64-bit ids
            Self::Token => 24,
            // One handle
            Self::Direct => 8,
            // One 64-bit ticket
            Self::WorkOnBehalf => 8,
        }
    }
}

/// `AlpcGetHeaderSize`: the size of a message attribute block that allocates
/// the attributes in `attribute_flags`. Bits that are not attributes add
/// nothing.
#[must_use]
pub fn header_size(attribute_flags: u32) -> usize {
    MESSAGE_ATTRIBUTES_SIZE
        + MessageAttribute::ALL
            .iter()
            .filter(|attribute| (attribute_flags & attribute.flag()) != 0)
            .map(|attribute| attribute.size())
            .sum::<usize>()
}

/// `AlpcGetMessageAttribute`: the byte offset in `block` of the data for
/// `attribute_flag`. Returns `None` when the flag is not a single attribute
/// bit, or when the block does not allocate that attribute.
#[must_use]
pub fn message_attribute_offset(block: &[u8], attribute_flag: u32) -> Option<usize> {
    if !attribute_flag.is_power_of_two() {
        return None;
    }
    let allocated = allocated_attributes(block)?;
    if (attribute_flag & allocated & MESSAGE_ATTRIBUTE_ALL) != attribute_flag {
        return None;
    }
    Some(header_size(
        allocated & !(attribute_flag | (attribute_flag - 1)),
    ))
}

/// Reads `AllocatedAttributes` from the start of `block`.
fn allocated_attributes(block: &[u8]) -> Option<u32> {
    match block {
        [b0, b1, b2, b3, ..] => Some(u32::from_ne_bytes([*b0, *b1, *b2, *b3])),
        _ => None,
    }
}

/// The buffer that [`initialize_message_attribute`] writes into. It mirrors
/// the C pair of a pointer and a size.
#[derive(Debug)]
pub enum MessageAttributeBuffer<'a> {
    /// A NULL pointer with a size. Only the size is checked, and nothing is
    /// written.
    Null {
        /// The buffer size in bytes.
        size: usize,
    },
    /// A writable buffer. Its length is the buffer size.
    Bytes(&'a mut [u8]),
}

/// `AlpcInitializeMessageAttribute`. Writes `AllocatedAttributes` set to
/// `attribute_flags` and `ValidAttributes` set to `0` into the first eight
/// bytes of `buffer`. Returns the size that the block needs.
///
/// # Errors
///
/// Returns [`AlpcError::BufferTooSmall`] when the buffer is smaller than
/// [`header_size`] of `attribute_flags`. Nothing is written in that case.
pub fn initialize_message_attribute(
    attribute_flags: u32,
    buffer: MessageAttributeBuffer<'_>,
) -> Result<usize, AlpcError> {
    let required_size = header_size(attribute_flags);
    let (size, target) = match buffer {
        MessageAttributeBuffer::Null { size } => (size, None),
        MessageAttributeBuffer::Bytes(bytes) => (bytes.len(), Some(bytes)),
    };
    if size < required_size {
        return Err(AlpcError::BufferTooSmall { required_size });
    }
    if let Some(dst) = target {
        write_header(dst, attribute_flags);
    }
    Ok(required_size)
}

/// Writes the header into the first eight bytes of `bytes`. The caller has
/// checked that `bytes` holds at least `MESSAGE_ATTRIBUTES_SIZE` bytes, so
/// `zip` writes the whole header.
fn write_header(bytes: &mut [u8], attribute_flags: u32) {
    let header = attribute_flags
        .to_ne_bytes()
        .into_iter()
        .chain(0u32.to_ne_bytes());
    for (dst, src) in bytes.iter_mut().zip(header) {
        *dst = src;
    }
}

/// The fields of `ALPC_PORT_ATTRIBUTES` that `NtAlpcCreatePort` reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortAttributes {
    /// `Flags`, a set of `ALPC_PORTFLG_*` bits.
    pub flags: u32,
    /// `MaxMessageLength`.
    pub max_message_length: usize,
}

/// The arguments of the `alpc_create_port` server request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortRequest {
    /// The port flags, as given.
    pub flags: u32,
    /// The maximum message length, as given or the default.
    pub max_message_length: usize,
}

/// Models the deterministic `NtAlpcCreatePort` checks before its server request.
/// Returns the request Wine sends to the server. `None` attributes send flags
/// `0` and the default maximum message length. `port_handle` is a nullable
/// output pointer to the model's `u64` handle value; a present slot is set to
/// zero before the flags are checked.
///
/// # Errors
///
/// Returns [`AlpcError::AccessViolation`] when `port_handle` is null, or
/// [`AlpcError::InvalidParameter`] when `flags` contains `0x100000`.
pub fn create_port_request(
    port_handle: Option<&mut u64>,
    attributes: Option<&PortAttributes>,
) -> Result<PortRequest, AlpcError> {
    let Some(output_handle) = port_handle else {
        return Err(AlpcError::AccessViolation);
    };
    *output_handle = 0;

    match attributes {
        None => Ok(PortRequest {
            flags: 0,
            max_message_length: DEFAULT_MAX_MESSAGE_LENGTH,
        }),
        Some(port) => {
            if (port.flags & REJECTED_PORT_FLAG) != 0 {
                return Err(AlpcError::InvalidParameter);
            }
            Ok(PortRequest {
                flags: port.flags,
                max_message_length: port.max_message_length,
            })
        }
    }
}

/// An `NtAlpc*` call that Wine's ntdll does not implement. Each one returns
/// `STATUS_NOT_IMPLEMENTED` and does nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnimplementedCall {
    /// `NtAlpcAcceptConnectPort` (`unix/alpc.c` line 40).
    AcceptConnectPort,
    /// `NtAlpcConnectPort` (`unix/alpc.c` line 53).
    ConnectPort,
    /// `NtAlpcDisconnectPort` (`unix/alpc.c` line 116).
    DisconnectPort,
    /// `NtAlpcSendWaitReceivePort` (`unix/alpc.c` line 128).
    SendWaitReceivePort,
    /// `NtAlpcImpersonateClientOfPort` (`unix/alpc.c` line 134).
    ImpersonateClientOfPort,
}

impl UnimplementedCall {
    /// The status that Wine returns for this call.
    #[must_use]
    pub const fn status(self) -> NtStatus {
        STATUS_NOT_IMPLEMENTED
    }
}

/// Failure of an ALPC helper. [`AlpcError::status`] gives the NTSTATUS that
/// Wine returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AlpcError {
    /// `STATUS_ACCESS_VIOLATION`: `port_handle` is NULL.
    AccessViolation,
    /// `STATUS_BUFFER_TOO_SMALL`. `required_size` is the size the block needs.
    BufferTooSmall {
        /// The size the block needs, in bytes.
        required_size: usize,
    },
    /// `STATUS_INVALID_PARAMETER`: the port flags include a bit that Wine
    /// rejects.
    InvalidParameter,
}

impl AlpcError {
    /// The NTSTATUS code for this error.
    #[must_use]
    pub fn status(self) -> NtStatus {
        match self {
            Self::AccessViolation => STATUS_ACCESS_VIOLATION,
            Self::BufferTooSmall { .. } => STATUS_BUFFER_TOO_SMALL,
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
        }
    }
}

impl fmt::Display for AlpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessViolation => f.write_str("port_handle is null"),
            Self::BufferTooSmall { required_size } => {
                write!(f, "buffer too small, {required_size} bytes required")
            }
            Self::InvalidParameter => f.write_str("invalid port flags"),
        }
    }
}

impl std::error::Error for AlpcError {}
