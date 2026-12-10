//! Safe model of the pure parts of Wine `dlls/ntdll` named pipes.
//!
//! The model keeps pipe configuration and state in owned Rust values. It does
//! not emulate kernel objects or Wine's asynchronous I/O machinery.
//!
//! # Out of scope
//!
//! - Real pipe handles, the wineserver, object security, and access-right checks
//!   performed before a server request reaches `named_pipe.c`.
//! - Win32 `\\.\pipe\` and `\??\pipe\` name translation. This module validates
//!   the NT object-manager prefix `\Device\NamedPipe\` only.
//! - A pipe-name length limit: the referenced Wine pipe path does not impose one.
//! - Waits, APCs, completion ports, cancellation, overlapped/blocking I/O timing,
//!   and pending operations that require threads.
//! - Peek, transceive, volume/file information, security information, and other
//!   FSCTL or information classes.
//! - Pipe creation deadlines and positive absolute timeouts. Wine forwards
//!   positive timeouts with a FIXME, so only relative timeout arithmetic is
//!   modelled.
//! - Wine's `todo_wine` expectation for an empty named-pipe object name. The
//!   Windows expectation `STATUS_OBJECT_NAME_INVALID` is modelled.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use crate::ntstatus::{
    NtStatus, STATUS_ACCESS_DENIED, STATUS_BUFFER_OVERFLOW, STATUS_ILLEGAL_FUNCTION,
    STATUS_INVALID_PARAMETER, STATUS_OBJECT_NAME_INVALID, STATUS_SUCCESS,
};

const STATUS_SHARING_VIOLATION: NtStatus = 0xC000_0043u32.cast_signed();
const STATUS_INSTANCE_NOT_AVAILABLE: NtStatus = 0xC000_00ABu32.cast_signed();
const STATUS_INVALID_PIPE_STATE: NtStatus = 0xC000_00ADu32.cast_signed();
const STATUS_PIPE_DISCONNECTED: NtStatus = 0xC000_00B0u32.cast_signed();
const STATUS_PIPE_CLOSING: NtStatus = 0xC000_00B1u32.cast_signed();
const STATUS_PIPE_CONNECTED: NtStatus = 0xC000_00B2u32.cast_signed();
const STATUS_PIPE_LISTENING: NtStatus = 0xC000_00B3u32.cast_signed();
const STATUS_PIPE_EMPTY: NtStatus = 0xC000_00D9u32.cast_signed();
const STATUS_PIPE_BROKEN: NtStatus = 0xC000_014Bu32.cast_signed();

/// Failure from a named-pipe validation or simulated operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeError {
    /// The object name does not have the required prefix or has no pipe name.
    InvalidName,
    /// A sharing, type, read-mode, completion-mode, or option value is invalid.
    InvalidParameter,
    /// The requested server access mask is zero.
    AccessDenied,
    /// A disposition other than OPEN, CREATE, or OPEN_IF was requested.
    InvalidDisposition,
    /// The requested number of instances exceeds the available capacity.
    InstanceNotAvailable,
    /// The existing pipe's sharing does not match, or CREATE collided.
    ExistingPipeDenied,
    /// The client requested an access direction not offered by the pipe.
    SharingViolation,
    /// The operation is not valid for the selected end or state.
    IllegalFunction,
    /// The operation requires a disconnected pipe.
    PipeDisconnected,
    /// The operation requires a listening pipe.
    PipeListening,
    /// The requested state transition is invalid.
    InvalidPipeState,
    /// The operation requires a connected pipe.
    PipeConnected,
    /// The pipe is closing.
    PipeClosing,
    /// The pipe has no queued data in nonblocking mode.
    PipeEmpty,
    /// A closed pipe has no queued data to read.
    PipeBroken,

    /// A positive timeout is an absolute deadline and is not modelled.
    AbsoluteTimeout,
    /// Timeout conversion exceeds the representable duration range.
    TimeoutOverflow,
}

impl PipeError {
    /// Returns the NTSTATUS represented by this error.
    pub fn status(self) -> NtStatus {
        match self {
            Self::InvalidName => STATUS_OBJECT_NAME_INVALID,
            Self::InvalidParameter => STATUS_INVALID_PARAMETER,
            Self::AccessDenied | Self::ExistingPipeDenied => STATUS_ACCESS_DENIED,
            Self::InvalidDisposition => STATUS_INVALID_PARAMETER,
            Self::InstanceNotAvailable => STATUS_INSTANCE_NOT_AVAILABLE,
            Self::SharingViolation => STATUS_SHARING_VIOLATION,
            Self::IllegalFunction => STATUS_ILLEGAL_FUNCTION,
            Self::PipeDisconnected => STATUS_PIPE_DISCONNECTED,
            Self::PipeListening => STATUS_PIPE_LISTENING,
            Self::InvalidPipeState => STATUS_INVALID_PIPE_STATE,
            Self::PipeConnected => STATUS_PIPE_CONNECTED,
            Self::PipeClosing => STATUS_PIPE_CLOSING,
            Self::PipeEmpty => STATUS_PIPE_EMPTY,
            Self::PipeBroken => STATUS_PIPE_BROKEN,
            Self::AbsoluteTimeout | Self::TimeoutOverflow => STATUS_INVALID_PARAMETER,
        }
    }
}

impl fmt::Display for PipeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "named pipe operation failed: {:?}", self)
    }
}

impl std::error::Error for PipeError {}

/// Validates an NT named-pipe object name and returns its literal remainder.
///
/// Prefix comparison is ASCII case-insensitive. Name separators and dot
/// segments in the remainder are not normalized.
///
/// # Errors
///
/// Returns [`PipeError::InvalidName`] when the prefix is missing or the
/// remainder is empty.
pub fn validate_pipe_name(name: &str) -> Result<&str, PipeError> {
    const PREFIX: &str = "\\Device\\NamedPipe\\";
    let prefix = name.get(..PREFIX.len()).ok_or(PipeError::InvalidName)?;
    if !prefix.eq_ignore_ascii_case(PREFIX) {
        return Err(PipeError::InvalidName);
    }
    let remainder = &name[PREFIX.len()..];
    if remainder.is_empty() {
        return Err(PipeError::InvalidName);
    }
    Ok(remainder)
}

/// Server directions shared with clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sharing {
    /// Clients may read from the server pipe.
    Read,
    /// Clients may write to the server pipe.
    Write,
    /// Clients may read and write.
    ReadWrite,
}

impl TryFrom<u32> for Sharing {
    type Error = PipeError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Read),
            2 => Ok(Self::Write),
            3 => Ok(Self::ReadWrite),
            _ => Err(PipeError::InvalidParameter),
        }
    }
}

impl Sharing {
    /// Returns the `FILE_PIPE_*` configuration corresponding to server sharing.
    pub fn configuration(self) -> PipeConfiguration {
        match self {
            Self::Read => PipeConfiguration::Outbound,
            Self::Write => PipeConfiguration::Inbound,
            Self::ReadWrite => PipeConfiguration::FullDuplex,
        }
    }

    fn allows(self, access: ClientAccess) -> bool {
        match access {
            ClientAccess::None => true,
            ClientAccess::Read => matches!(self, Self::Read | Self::ReadWrite),
            ClientAccess::Write => matches!(self, Self::Write | Self::ReadWrite),
            ClientAccess::ReadWrite => matches!(self, Self::ReadWrite),
        }
    }
}

/// Windows named-pipe server configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeConfiguration {
    /// `FILE_PIPE_INBOUND`.
    Inbound,
    /// `FILE_PIPE_OUTBOUND`.
    Outbound,
    /// `FILE_PIPE_FULL_DUPLEX`.
    FullDuplex,
}

/// Windows file creation disposition supported for named pipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    /// Open an existing pipe.
    Open,
    /// Create only if the name is unused.
    Create,
    /// Open an existing pipe or create it.
    OpenIf,
}

impl TryFrom<u32> for Disposition {
    type Error = PipeError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Open),
            2 => Ok(Self::Create),
            3 => Ok(Self::OpenIf),
            _ => Err(PipeError::InvalidDisposition),
        }
    }
}

/// The framing type used for writes by the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeType {
    /// Writes form a byte stream.
    Byte,
    /// Each write is a distinct message.
    Message,
}

/// The framing mode used when reading an end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadMode {
    /// Reads may combine bytes across writes.
    Byte,
    /// Reads stop at a message boundary.
    Message,
}

/// Whether an empty read waits or reports immediately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionMode {
    /// An empty read is pending.
    Blocking,
    /// An empty read returns `STATUS_PIPE_EMPTY`.
    NonBlocking,
}

/// Validated parameters for creating a named-pipe server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreateOptions {
    sharing: Sharing,
    disposition: Disposition,
    pipe_type: PipeType,
    read_mode: ReadMode,
    completion_mode: CompletionMode,
    max_instances: u32,
    inbound_quota: Option<u32>,
    outbound_quota: Option<u32>,
}

impl CreateOptions {
    /// Validates server creation arguments in Wine's check order.
    ///
    /// `pipe_type` accepts 0 for byte mode and 1 for message mode; the mode
    /// fields accept 0 or 1. `sharing` accepts READ=1, WRITE=2, or both=3.
    /// Inbound and outbound quotas remain unspecified unless supplied with
    /// [`Self::with_quotas`].
    ///
    /// # Errors
    ///
    /// Returns an error for zero/invalid sharing, illegal read/type
    /// combinations, zero access, or an unsupported disposition.
    pub fn new(
        access: u32,
        sharing: u32,
        disposition: u32,
        pipe_type: u32,
        read_mode: u32,
        completion_mode: u32,
        max_instances: u32,
    ) -> Result<Self, PipeError> {
        let parsed_sharing = Sharing::try_from(sharing)?;
        let parsed_type = match pipe_type {
            0 => PipeType::Byte,
            1 => PipeType::Message,
            _ => return Err(PipeError::InvalidParameter),
        };
        let parsed_read_mode = match read_mode {
            0 => ReadMode::Byte,
            1 => ReadMode::Message,
            _ => return Err(PipeError::InvalidParameter),
        };
        let parsed_completion = match completion_mode {
            0 => CompletionMode::Blocking,
            1 => CompletionMode::NonBlocking,
            _ => return Err(PipeError::InvalidParameter),
        };
        if parsed_read_mode == ReadMode::Message && parsed_type != PipeType::Message {
            return Err(PipeError::InvalidParameter);
        }
        if access == 0 {
            return Err(PipeError::AccessDenied);
        }
        let parsed_disposition = Disposition::try_from(disposition)?;
        Ok(Self {
            sharing: parsed_sharing,
            disposition: parsed_disposition,
            pipe_type: parsed_type,
            read_mode: parsed_read_mode,
            completion_mode: parsed_completion,
            max_instances,
            inbound_quota: None,
            outbound_quota: None,
        })
    }

    /// Returns the validated server sharing mode.
    pub fn sharing(self) -> Sharing {
        self.sharing
    }

    /// Returns the validated pipe write framing type.
    pub fn pipe_type(self) -> PipeType {
        self.pipe_type
    }

    /// Returns the configured maximum instance count.
    pub fn max_instances(self) -> u32 {
        self.max_instances
    }

    /// Sets the explicit inbound and outbound buffer quotas.
    ///
    /// Local-information queries return these values as `Some`; until this
    /// method is called, the model reports the quotas as unknown.
    #[must_use]
    pub fn with_quotas(mut self, inbound_quota: u32, outbound_quota: u32) -> Self {
        self.inbound_quota = Some(inbound_quota);
        self.outbound_quota = Some(outbound_quota);
        self
    }
}

/// Existing instance counts and sharing for a named pipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeLimits {
    /// Existing server sharing.
    pub sharing: Sharing,
    /// Maximum instances requested by the existing server.
    pub max_instances: u32,
    /// Currently-created instances.
    pub instances: u32,
}

/// Checks whether a create request can open or collide with an existing name.
///
/// # Errors
///
/// Returns instance-unavailable before checking sharing or CREATE collisions;
/// otherwise returns access denied on either collision condition.
pub fn check_existing(limits: &PipeLimits, requested: &CreateOptions) -> Result<(), PipeError> {
    if limits.max_instances <= limits.instances {
        return Err(PipeError::InstanceNotAvailable);
    }
    if limits.sharing != requested.sharing || requested.disposition == Disposition::Create {
        return Err(PipeError::ExistingPipeDenied);
    }
    Ok(())
}

/// Directions requested when opening a pipe as a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientAccess {
    /// Request no data direction.
    None,
    /// Read data from the server.
    Read,
    /// Write data to the server.
    Write,
    /// Read and write data.
    ReadWrite,
}

/// Checks that each requested client direction is offered by the server.
///
/// # Errors
///
/// Returns a sharing violation if the server does not offer every direction.
pub fn check_client_open(sharing: Sharing, access: ClientAccess) -> Result<(), PipeError> {
    if sharing.allows(access) {
        Ok(())
    } else {
        Err(PipeError::SharingViolation)
    }
}

/// Which endpoint performs a simulated operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The creating server endpoint.
    Server,
    /// A connected client endpoint.
    Client,
}

/// State shared by the ends of one simulated pipe instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeState {
    /// The server has not begun listening or has disconnected.
    Disconnected,
    /// The server is accepting a client.
    Listening,
    /// A client and server are connected.
    Connected,
    /// The peer closed while the other end may still have queued data.
    Closing,
}

/// Read and completion modes returned by `FilePipeInformation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeInformation {
    /// Whether reads use byte or message framing.
    pub read_mode: ReadMode,
    /// Whether empty reads wait or return immediately.
    pub completion_mode: CompletionMode,
}

/// Modeled fields from `FILE_PIPE_LOCAL_INFORMATION`.
///
/// The model omits `CurrentInstances`, which depends on named-object lifetime.
/// `ReadDataAvailable` counts unread payload bytes in the queried endpoint's
/// inbox. `WriteQuotaAvailable` uses payload-byte accounting and does not model
/// native buffer-allocation overhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeLocalInformation {
    /// Pipe write framing type (`NamedPipeType`).
    pub pipe_type: PipeType,
    /// Server direction configuration (`NamedPipeConfiguration`).
    pub configuration: PipeConfiguration,
    /// Configured maximum number of instances.
    pub maximum_instances: u32,
    /// Explicit inbound quota, or `None` when it was not supplied to the model.
    pub inbound_quota: Option<u32>,
    /// Explicit outbound quota, or `None` when it was not supplied to the model.
    pub outbound_quota: Option<u32>,
    /// Unread payload bytes in the queried endpoint's inbox.
    pub read_data_available: usize,
    /// Remaining configured quota for writes from this endpoint.
    ///
    /// The model charges unread payload bytes in the peer inbox one-for-one;
    /// returns `None` when the corresponding quota was not supplied.
    pub write_quota_available: Option<u32>,
    /// Current modeled pipe state (`NamedPipeState`).
    pub state: PipeState,
    /// Endpoint represented by the query (`NamedPipeEnd`).
    pub end: Side,
}

/// Result of an operation that can remain pending in blocking mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request<T> {
    /// The operation completed synchronously.
    Complete(T),
    /// The operation waits for another endpoint or queued data.
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    bytes: Vec<u8>,
    offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct MessageQueue {
    messages: VecDeque<Message>,
}

impl MessageQueue {
    fn push(&mut self, bytes: &[u8]) {
        self.messages.push_back(Message {
            bytes: bytes.to_vec(),
            offset: 0,
        });
    }

    fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    fn remaining_bytes(&self) -> usize {
        self.messages.iter().fold(0usize, |total, message| {
            total.saturating_add(message.bytes.len().saturating_sub(message.offset))
        })
    }

    fn read(&mut self, out_len: usize, mode: ReadMode) -> ReadOutcome {
        let mut data = Vec::new();
        if mode == ReadMode::Message {
            if let Some(message) = self.messages.front_mut() {
                let remaining = message.bytes.len().saturating_sub(message.offset);
                let amount = out_len.min(remaining);
                data.extend(
                    message
                        .bytes
                        .iter()
                        .skip(message.offset)
                        .take(amount)
                        .copied(),
                );
                message.offset += amount;
                let overflow = message.offset < message.bytes.len();
                if !overflow {
                    self.messages.pop_front();
                }
                return ReadOutcome { data, overflow };
            }
        } else {
            while data.len() < out_len {
                let Some(message) = self.messages.front_mut() else {
                    break;
                };
                let remaining = message.bytes.len().saturating_sub(message.offset);
                let amount = (out_len - data.len()).min(remaining);
                data.extend(
                    message
                        .bytes
                        .iter()
                        .skip(message.offset)
                        .take(amount)
                        .copied(),
                );
                message.offset += amount;
                if message.offset == message.bytes.len() {
                    self.messages.pop_front();
                } else if amount == 0 {
                    break;
                }
            }
        }
        ReadOutcome {
            data,
            overflow: false,
        }
    }
}

/// Data and completion status from a pipe read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOutcome {
    data: Vec<u8>,
    overflow: bool,
}

impl ReadOutcome {
    /// Returns bytes copied by the read.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns whether a message-mode read left part of a message queued.
    pub fn overflowed(&self) -> bool {
        self.overflow
    }

    /// Returns `STATUS_BUFFER_OVERFLOW` for a partial message, else success.
    pub fn status(&self) -> NtStatus {
        if self.overflow {
            STATUS_BUFFER_OVERFLOW
        } else {
            STATUS_SUCCESS
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct End {
    read_mode: ReadMode,
    completion_mode: CompletionMode,
    inbox: MessageQueue,
}

/// An in-memory state and framing model for one named-pipe instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipeInstance {
    state: PipeState,
    pipe_type: PipeType,
    configuration: PipeConfiguration,
    maximum_instances: u32,
    inbound_quota: Option<u32>,
    outbound_quota: Option<u32>,
    server: End,
    client: End,
}

impl PipeInstance {
    /// Creates a disconnected instance from validated server options.
    pub fn new(options: &CreateOptions) -> Self {
        Self {
            state: PipeState::Disconnected,
            pipe_type: options.pipe_type,
            configuration: options.sharing.configuration(),
            maximum_instances: options.max_instances,
            inbound_quota: options.inbound_quota,
            outbound_quota: options.outbound_quota,
            server: End {
                read_mode: options.read_mode,
                completion_mode: options.completion_mode,
                inbox: MessageQueue::default(),
            },
            client: End {
                read_mode: ReadMode::Byte,
                completion_mode: CompletionMode::Blocking,
                inbox: MessageQueue::default(),
            },
        }
    }

    /// Returns the current instance state.
    pub fn state(&self) -> PipeState {
        self.state
    }

    fn validate_information_query(&self, side: Side) -> Result<(), PipeError> {
        if self.state == PipeState::Disconnected && side == Side::Client {
            Err(PipeError::PipeDisconnected)
        } else {
            Ok(())
        }
    }

    fn available_write_quota(quota: u32, queued_bytes: usize) -> u32 {
        match u32::try_from(queued_bytes) {
            Ok(queued_bytes_u32) => quota.saturating_sub(queued_bytes_u32),
            Err(_) => {
                // More queued payload than u32 can represent exceeds every u32 quota.
                0
            }
        }
    }

    /// Returns the modeled host-independent local information for one endpoint.
    ///
    /// Queue- and handle-lifetime-dependent fields are intentionally omitted
    /// from the returned snapshot.
    ///
    /// # Errors
    ///
    /// Returns [`PipeError::PipeDisconnected`] when querying a disconnected
    /// client endpoint.
    pub fn query_local_information(&self, side: Side) -> Result<PipeLocalInformation, PipeError> {
        self.validate_information_query(side)?;
        let (read_queue, write_queue, write_quota) = match side {
            Side::Server => (&self.server.inbox, &self.client.inbox, self.outbound_quota),
            Side::Client => (&self.client.inbox, &self.server.inbox, self.inbound_quota),
        };
        let write_quota_available = write_quota
            .map(|quota| Self::available_write_quota(quota, write_queue.remaining_bytes()));
        Ok(PipeLocalInformation {
            pipe_type: self.pipe_type,
            configuration: self.configuration,
            maximum_instances: self.maximum_instances,
            inbound_quota: self.inbound_quota,
            outbound_quota: self.outbound_quota,
            read_data_available: read_queue.remaining_bytes(),
            write_quota_available,
            state: self.state,
            end: side,
        })
    }

    /// Returns read and completion modes for one endpoint.
    ///
    /// # Errors
    ///
    /// Returns [`PipeError::PipeDisconnected`] when querying a disconnected
    /// client endpoint.
    pub fn query_pipe_information(&self, side: Side) -> Result<PipeInformation, PipeError> {
        self.validate_information_query(side)?;
        let end = match side {
            Side::Server => &self.server,
            Side::Client => &self.client,
        };
        Ok(PipeInformation {
            read_mode: end.read_mode,
            completion_mode: end.completion_mode,
        })
    }

    /// Starts or repeats a server listen request.
    ///
    /// # Errors
    ///
    /// Returns the corresponding pipe-state status, or ILLEGAL_FUNCTION for a
    /// client endpoint.
    pub fn listen(&mut self, side: Side) -> Result<Request<()>, PipeError> {
        if side == Side::Client {
            return Err(PipeError::IllegalFunction);
        }
        match self.state {
            PipeState::Disconnected => self.state = PipeState::Listening,
            PipeState::Listening => {}
            PipeState::Connected => return Err(PipeError::PipeConnected),
            PipeState::Closing => return Err(PipeError::PipeClosing),
        }
        if self.server.completion_mode == CompletionMode::NonBlocking {
            Err(PipeError::PipeListening)
        } else {
            Ok(Request::Pending)
        }
    }

    /// Connects a client to a listening server.
    ///
    /// # Errors
    ///
    /// Returns INVALID_PIPE_STATE unless the server is listening.
    pub fn connect(&mut self) -> Result<(), PipeError> {
        if self.state != PipeState::Listening {
            return Err(PipeError::InvalidPipeState);
        }
        self.state = PipeState::Connected;
        Ok(())
    }

    /// Disconnects a connected or closing instance from its server end.
    ///
    /// # Errors
    ///
    /// Returns PIPE_LISTENING or PIPE_DISCONNECTED when the state cannot be
    /// disconnected.
    pub fn disconnect(&mut self) -> Result<(), PipeError> {
        match self.state {
            PipeState::Connected | PipeState::Closing => {
                self.state = PipeState::Disconnected;
                self.server.inbox.messages.clear();
                self.client.inbox.messages.clear();
                Ok(())
            }
            PipeState::Listening => Err(PipeError::PipeListening),
            PipeState::Disconnected => Err(PipeError::PipeDisconnected),
        }
    }

    /// Marks a connected client close, leaving queued server-side data readable.
    ///
    /// # Errors
    ///
    /// Returns PIPE_DISCONNECTED when no connected peer exists.
    pub fn close_client(&mut self) -> Result<(), PipeError> {
        if self.state != PipeState::Connected {
            return Err(PipeError::PipeDisconnected);
        }
        self.state = PipeState::Closing;
        Ok(())
    }

    /// Marks a connected server end closed, leaving queued client-side data readable.
    ///
    /// # Errors
    ///
    /// Returns [`PipeError::PipeDisconnected`] unless the instance is connected.
    pub fn close_server(&mut self) -> Result<(), PipeError> {
        if self.state != PipeState::Connected {
            return Err(PipeError::PipeDisconnected);
        }
        self.state = PipeState::Closing;
        Ok(())
    }

    /// Writes one byte sequence to the opposite endpoint's queue.
    ///
    /// # Errors
    ///
    /// Returns the state-specific status for a disconnected, listening, or
    /// closing instance.
    pub fn write(&mut self, from: Side, data: &[u8]) -> Result<(), PipeError> {
        match self.state {
            PipeState::Connected => {}
            PipeState::Disconnected => return Err(PipeError::PipeDisconnected),
            PipeState::Listening => return Err(PipeError::PipeListening),
            PipeState::Closing => return Err(PipeError::PipeClosing),
        }
        if self.pipe_type == PipeType::Byte && data.is_empty() {
            return Ok(());
        }
        match from {
            Side::Server => self.client.inbox.push(data),
            Side::Client => self.server.inbox.push(data),
        }
        Ok(())
    }

    /// Reads from the selected endpoint using its configured read mode.
    ///
    /// # Errors
    ///
    /// Returns disconnected/listening/broken/empty statuses when reading is
    /// not currently possible.
    pub fn read(&mut self, side: Side, out_len: usize) -> Result<Request<ReadOutcome>, PipeError> {
        let end = match side {
            Side::Server => &mut self.server,
            Side::Client => &mut self.client,
        };
        if self.state == PipeState::Disconnected {
            return Err(PipeError::PipeDisconnected);
        }
        if self.state == PipeState::Listening {
            return Err(PipeError::PipeListening);
        }
        if self.state == PipeState::Closing && end.inbox.is_empty() {
            return Err(PipeError::PipeBroken);
        }
        if end.inbox.is_empty() {
            return match end.completion_mode {
                CompletionMode::Blocking => Ok(Request::Pending),
                CompletionMode::NonBlocking => Err(PipeError::PipeEmpty),
            };
        }
        Ok(Request::Complete(end.inbox.read(out_len, end.read_mode)))
    }

    /// Flushes the endpoint's queued writes.
    ///
    /// # Errors
    ///
    /// Returns PIPE_DISCONNECTED for a disconnected client end.
    pub fn flush(&self, side: Side) -> Result<(), PipeError> {
        if self.state == PipeState::Disconnected && side == Side::Client {
            Err(PipeError::PipeDisconnected)
        } else {
            Ok(())
        }
    }

    /// Applies `FilePipeInformation` read and completion mode values.
    ///
    /// # Errors
    ///
    /// Returns INVALID_PARAMETER for out-of-range flags or message reads on a
    /// byte-type pipe, and PIPE_DISCONNECTED for a disconnected client end.
    pub fn set_information(
        &mut self,
        side: Side,
        read_mode: u32,
        completion_mode: u32,
    ) -> Result<(), PipeError> {
        if read_mode > 1 || completion_mode > 1 {
            return Err(PipeError::InvalidParameter);
        }
        if self.state == PipeState::Disconnected && side == Side::Client {
            return Err(PipeError::PipeDisconnected);
        }
        if read_mode == 1 && self.pipe_type == PipeType::Byte {
            return Err(PipeError::InvalidParameter);
        }
        let end = match side {
            Side::Server => &mut self.server,
            Side::Client => &mut self.client,
        };
        end.read_mode = if read_mode == 0 {
            ReadMode::Byte
        } else {
            ReadMode::Message
        };
        end.completion_mode = if completion_mode == 0 {
            CompletionMode::Blocking
        } else {
            CompletionMode::NonBlocking
        };
        Ok(())
    }
}

/// Converts a relative NT timeout in negative 100-nanosecond units to a
/// duration. Zero maps to zero; positive values are absolute and unsupported.
///
/// # Errors
///
/// Returns [`PipeError::AbsoluteTimeout`] for positive values and
/// [`PipeError::TimeoutOverflow`] when converting the magnitude overflows.
pub fn relative_timeout(timeout_100ns: i64) -> Result<Duration, PipeError> {
    if timeout_100ns > 0 {
        return Err(PipeError::AbsoluteTimeout);
    }
    let ticks = timeout_100ns.unsigned_abs();
    let nanoseconds = ticks.checked_mul(100).ok_or(PipeError::TimeoutOverflow)?;
    Ok(Duration::from_nanos(nanoseconds))
}
