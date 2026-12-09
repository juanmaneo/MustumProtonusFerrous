//! Safe model of the pure parts of the LPC (local procedure call) port API:
//! the message header layout, the message types, and the size rules that
//! `dlls/ntdll/tests/port.c` checks.
//!
//! Port notes:
//! - The C `LPC_MESSAGE` is a fixed header followed by `Data[]`. This module
//!   models the 64-bit layout, `LPC_MESSAGE64` in the test. The test uses it
//!   on Wow64, and it is the same as the native 64-bit `LPC_MESSAGE`. The
//!   header is [`MESSAGE_HEADER_LEN`] = 40 bytes.
//! - [`Message::encode`] and [`Message::decode`] write and read the fields at
//!   their C offsets in little-endian order. The C struct uses host order.
//! - `DataSize` and `MessageSize` are `USHORT` in C. [`Message::encode`]
//!   rejects a payload whose size does not fit in these fields.
//! - [`Message::decode`] requires `DataSize + MESSAGE_HEADER_LEN == MessageSize`.
//!   The test always writes both fields that way. The model rejects any other
//!   pair rather than choosing which field to trust.
//! - Bytes after `MessageSize` are ignored, since the C copy reads only
//!   `MessageSize` bytes.
//! - [`MessageType`] holds the `LPC_*` values defined in the test (lines
//!   92-102). A value outside that set is an error, as the test's `default:`
//!   branch reports it.
//!
//! # Out of scope
//!
//! - The port calls: `NtCreatePort`, `NtConnectPort`, `NtListenPort`,
//!   `NtAcceptConnectPort`, `NtCompleteConnectPort`, `NtRequestPort`,
//!   `NtRequestWaitReplyPort`, `NtReplyPort`, `NtReplyWaitReceivePort` and
//!   `NtRegisterThreadTerminatePort`. In Wine 11.22 they are
//!   `STATUS_NOT_IMPLEMENTED` stubs in `dlls/ntdll/unix/sync.c` (lines
//!   3068-3222). No connection, accept or reply behaviour exists to port.
//! - Connection state and the ordering rules between calls (for example
//!   accept before complete). They belong to a live port, which the stubs do
//!   not have.
//! - Delivery between threads and processes, and the wineserver queues.
//! - Sections (`LPC_SECTION_WRITE`, `LPC_SECTION_READ`) and virtual ranges.
//!   `VirtualRangesOffset` is skipped when decoding and written as zero.
//! - `PORT_MAXIMUM_MESSAGE_LENGTH`. It is not defined anywhere in the Wine
//!   11.22 tree, so the only limit modelled is the 16-bit size field.
//! - ALPC messages (`ALPC_PORT_MESSAGE`, `dlls/ntdll/unix/alpc.c`). They have
//!   their own structures and are a different protocol.
//! - Generation of client IDs and message IDs. The model stores the values it
//!   is given.

use std::error::Error;
use std::fmt;

/// Size of the header in front of `Data`: the offset of `Data` in
/// `LPC_MESSAGE64`. It is four `USHORT` fields (8 bytes), `CLIENT_ID` (two
/// 8-byte values), `MessageId` (8) and `SectionSize` (8).
pub const MESSAGE_HEADER_LEN: usize = 40;

/// The `LPC_*` message types from `tests/port.c` (lines 92-102).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum MessageType {
    /// `UNUSED_MSG_TYPE`: the message has no type.
    Unused = 0,
    /// `LPC_REQUEST`: a request that expects a reply.
    Request = 1,
    /// `LPC_REPLY`: the reply to a request.
    Reply = 2,
    /// `LPC_DATAGRAM`: a message that expects no reply.
    Datagram = 3,
    /// `LPC_LOST_REPLY`.
    LostReply = 4,
    /// `LPC_PORT_CLOSED`.
    PortClosed = 5,
    /// `LPC_CLIENT_DIED`.
    ClientDied = 6,
    /// `LPC_EXCEPTION`.
    Exception = 7,
    /// `LPC_DEBUG_EVENT`.
    DebugEvent = 8,
    /// `LPC_ERROR_EVENT`.
    ErrorEvent = 9,
    /// `LPC_CONNECTION_REQUEST`: a connection request from a client.
    ConnectionRequest = 10,
}

impl TryFrom<u16> for MessageType {
    type Error = PortError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Ok(match value {
            0 => Self::Unused,
            1 => Self::Request,
            2 => Self::Reply,
            3 => Self::Datagram,
            4 => Self::LostReply,
            5 => Self::PortClosed,
            6 => Self::ClientDied,
            7 => Self::Exception,
            8 => Self::DebugEvent,
            9 => Self::ErrorEvent,
            10 => Self::ConnectionRequest,
            _ => return Err(PortError::UnknownMessageType(value)),
        })
    }
}

impl From<MessageType> for u16 {
    fn from(message_type: MessageType) -> Self {
        message_type as u16
    }
}

/// The `CLIENT_ID` in the header: the sending process and thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClientId {
    /// `UniqueProcess`.
    pub unique_process: u64,
    /// `UniqueThread`.
    pub unique_thread: u64,
}

/// An owned LPC message: the 64-bit header fields and the data bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// `MessageType`.
    pub message_type: MessageType,
    /// `ClientId`.
    pub client_id: ClientId,
    /// `MessageId`.
    pub message_id: u64,
    /// `SectionSize`.
    pub section_size: u64,
    data: Vec<u8>,
}

/// Failure to encode or decode an LPC message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortError {
    /// The bytes end before a field or the declared data. `needed` is the
    /// byte count that was required, `available` the byte count given.
    TooShort { needed: usize, available: usize },
    /// `MessageSize` is smaller than the header.
    BadMessageSize { message_size: u16 },
    /// `DataSize + MESSAGE_HEADER_LEN` is not equal to `MessageSize`.
    DataSizeMismatch { data_size: u16, message_size: u16 },
    /// The type value is not one of the `LPC_*` types.
    UnknownMessageType(u16),
    /// The data is `len` bytes, which does not fit in the 16-bit size
    /// fields once the header is added.
    TooLong { len: usize },
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { needed, available } => {
                write!(f, "LPC message needs {needed} bytes, got {available}")
            }
            Self::BadMessageSize { message_size } => {
                write!(
                    f,
                    "LPC message size {message_size} is smaller than the header"
                )
            }
            Self::DataSizeMismatch {
                data_size,
                message_size,
            } => write!(
                f,
                "LPC data size {data_size} does not match message size {message_size}"
            ),
            Self::UnknownMessageType(value) => write!(f, "unknown LPC message type {value}"),
            Self::TooLong { len } => {
                write!(f, "LPC data of {len} bytes does not fit in a 16-bit size")
            }
        }
    }
}

impl Error for PortError {}

impl Message {
    /// Creates a message of `message_type` with a copy of `data`. The
    /// `ClientId`, `MessageId` and `SectionSize` start at zero.
    pub fn new(message_type: MessageType, data: &[u8]) -> Self {
        Self {
            message_type,
            client_id: ClientId::default(),
            message_id: 0,
            section_size: 0,
            data: data.to_vec(),
        }
    }

    /// Returns the data bytes, as the C `Data[]` array holds them.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Writes the message as the C `LPC_MESSAGE64` bytes: the header, then the
    /// data.
    ///
    /// # Errors
    ///
    /// Returns [`PortError::TooLong`] when the data is too long for
    /// `DataSize`, or when the header plus data is too long for `MessageSize`.
    pub fn encode(&self) -> Result<Vec<u8>, PortError> {
        let too_long = |len| PortError::TooLong { len };
        let data_size = u16::try_from(self.data.len()).map_err(|_| too_long(self.data.len()))?;
        let message_size = u16::try_from(MESSAGE_HEADER_LEN + self.data.len())
            .map_err(|_| too_long(self.data.len()))?;

        let mut out = Vec::with_capacity(usize::from(message_size));
        out.extend_from_slice(&data_size.to_le_bytes());
        out.extend_from_slice(&message_size.to_le_bytes());
        out.extend_from_slice(&u16::from(self.message_type).to_le_bytes());
        // VirtualRangesOffset: no virtual ranges are modelled.
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.client_id.unique_process.to_le_bytes());
        out.extend_from_slice(&self.client_id.unique_thread.to_le_bytes());
        out.extend_from_slice(&self.message_id.to_le_bytes());
        out.extend_from_slice(&self.section_size.to_le_bytes());
        out.extend_from_slice(&self.data);
        Ok(out)
    }

    /// Reads a message from the start of `bytes` in the `LPC_MESSAGE64`
    /// layout. Bytes after `MessageSize` are ignored.
    ///
    /// # Errors
    ///
    /// - [`PortError::TooShort`] when `bytes` ends inside the header or inside
    ///   the declared data.
    /// - [`PortError::UnknownMessageType`] when the type is not an `LPC_*` value.
    /// - [`PortError::BadMessageSize`] when `MessageSize` is smaller than the
    ///   header.
    /// - [`PortError::DataSizeMismatch`] when `DataSize` and `MessageSize` do
    ///   not agree.
    pub fn decode(bytes: &[u8]) -> Result<Self, PortError> {
        let mut reader = Reader::new(bytes);
        let data_size = u16::from_le_bytes(reader.take_array()?);
        let message_size = u16::from_le_bytes(reader.take_array()?);
        let message_type = MessageType::try_from(u16::from_le_bytes(reader.take_array()?))?;
        reader.take_array::<2>()?;
        let unique_process = u64::from_le_bytes(reader.take_array()?);
        let unique_thread = u64::from_le_bytes(reader.take_array()?);
        let message_id = u64::from_le_bytes(reader.take_array()?);
        let section_size = u64::from_le_bytes(reader.take_array()?);

        if usize::from(message_size) < MESSAGE_HEADER_LEN {
            return Err(PortError::BadMessageSize { message_size });
        }
        if usize::from(data_size) + MESSAGE_HEADER_LEN != usize::from(message_size) {
            return Err(PortError::DataSizeMismatch {
                data_size,
                message_size,
            });
        }
        let data = reader.take_slice(usize::from(data_size))?;

        Ok(Self {
            message_type,
            client_id: ClientId {
                unique_process,
                unique_thread,
            },
            message_id,
            section_size,
            data: data.to_vec(),
        })
    }
}

/// A forward cursor over the message bytes. Each read fails with
/// [`PortError::TooShort`] instead of reading past the end.
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take_array<const N: usize>(&mut self) -> Result<[u8; N], PortError> {
        let chunk = self.take_slice(N)?;
        let mut out = [0u8; N];
        for (dst, src) in out.iter_mut().zip(chunk) {
            *dst = *src;
        }
        Ok(out)
    }

    fn take_slice(&mut self, len: usize) -> Result<&'a [u8], PortError> {
        let end = self.pos + len;
        let chunk = self.bytes.get(self.pos..end).ok_or(PortError::TooShort {
            needed: end,
            available: self.bytes.len(),
        })?;
        self.pos = end;
        Ok(chunk)
    }
}
