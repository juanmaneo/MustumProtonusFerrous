//! `InMemoryRandomAccessStream` (`streams.c`).

use crate::{
    operation::empty_write, Buffer, Hresult, Interface, ReadOperation, WriteOperation,
    E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, E_POINTER, HRESULT_ERROR_DISK_FULL, RO_E_CLOSED, S_OK,
};

/// `InputStreamOptions_None` (the C callback ignores options).
pub const INPUT_STREAM_OPTIONS_NONE: u32 = 0;

/// The single shared state behind the random access, input, output and closable interfaces.
/// Seeking does not change the size, and closing does not discard the data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryStream {
    data: Vec<u8>,
    size: usize,
    pos: usize,
    closed: bool,
}

impl MemoryStream {
    /// `memory_stream_create`: zero-initialized stream.
    pub fn new() -> Self {
        Self::default()
    }

    /// `memory_stream_random_access_QueryInterface` (input/output and closable delegate here).
    pub fn query_interface(&self, iid: Interface) -> Result<Interface, Hresult> {
        match iid {
            Interface::IUnknown | Interface::IInspectable | Interface::IRandomAccessStream => {
                Ok(Interface::IRandomAccessStream)
            }
            Interface::IInputStream | Interface::IOutputStream | Interface::IClosable => Ok(iid),
            _ => Err(E_NOINTERFACE),
        }
    }

    /// `get_Size`: writes zero on a closed stream.
    pub fn size(&self) -> (Hresult, u64) {
        if self.closed {
            (RO_E_CLOSED, 0)
        } else {
            (S_OK, self.size as u64)
        }
    }

    /// `put_Size`: reserves capacity without moving the current position or clearing old data.
    pub fn set_size(&mut self, size: u64) -> Hresult {
        if self.closed {
            return RO_E_CLOSED;
        }
        let Ok(size) = usize::try_from(size) else {
            return HRESULT_ERROR_DISK_FULL;
        };
        if let Err(hr) = self.require_capacity(size) {
            return hr;
        }
        self.size = size;
        S_OK
    }

    /// `get_Position`: still writes the position after close.
    pub fn position(&self) -> (Hresult, u64) {
        (
            if self.closed { RO_E_CLOSED } else { S_OK },
            self.pos as u64,
        )
    }

    /// `Seek`: accepts positions beyond the end of the data.
    pub fn seek(&mut self, position: u64) -> Hresult {
        if self.closed {
            return RO_E_CLOSED;
        }
        let Ok(position) = usize::try_from(position) else {
            return HRESULT_ERROR_DISK_FULL;
        };
        self.pos = position;
        S_OK
    }

    /// `get_CanRead`: remains true after closing.
    pub fn can_read(&self) -> (Hresult, bool) {
        (S_OK, true)
    }

    /// `get_CanWrite`: remains true after closing.
    pub fn can_write(&self) -> (Hresult, bool) {
        (S_OK, true)
    }

    /// `IClosable_Close`: idempotent.
    pub fn close(&mut self) -> Hresult {
        self.closed = true;
        S_OK
    }

    /// `ReadAsync`: NULL is checked before closed. The synchronous callback checks capacity
    /// against `count`, not against the current buffer length, and changes its length to the
    /// actual number of bytes read. `options` is ignored by `streams.c`.
    pub fn read(
        &mut self,
        buffer: Option<&Buffer>,
        count: u32,
        _options: u32,
    ) -> Result<ReadOperation, Hresult> {
        let Some(buffer) = buffer else {
            return Err(E_POINTER);
        };
        if self.closed {
            return Err(RO_E_CLOSED);
        }
        if buffer.capacity() < count {
            return Ok(ReadOperation::finished(E_INVALIDARG, None));
        }
        let available = self.size.saturating_sub(self.pos);
        let length = available.min(count as usize);
        let end = self.pos + length;
        // When the cursor is past the end of the backing buffer, the count is zero.
        let bytes = if length == 0 {
            &[][..]
        } else {
            &self.data[self.pos..end]
        };
        buffer.fill(bytes);
        self.pos = end.max(self.pos);
        Ok(ReadOperation::finished(S_OK, Some(buffer.clone())))
    }

    /// `WriteAsync`: NULL is checked before closed; only `buffer.length()` bytes are written.
    /// An empty write has no result value and does not extend the size even when past the end.
    pub fn write(&mut self, buffer: Option<&Buffer>) -> Result<WriteOperation, Hresult> {
        let Some(buffer) = buffer else {
            return Err(E_POINTER);
        };
        if self.closed {
            return Err(RO_E_CLOSED);
        }
        let bytes = buffer.valid_bytes();
        if bytes.is_empty() {
            return Ok(empty_write());
        }
        let Some(end) = self.pos.checked_add(bytes.len()) else {
            return Ok(WriteOperation::finished(HRESULT_ERROR_DISK_FULL, None));
        };
        if let Err(hr) = self.require_capacity(end) {
            return Ok(WriteOperation::finished(hr, None));
        }
        self.data[self.pos..end].copy_from_slice(&bytes);
        self.pos = end;
        self.size = self.size.max(self.pos);
        Ok(WriteOperation::finished(S_OK, Some(buffer.length())))
    }

    /// `GetInputStreamAt`: a stub (also on closed streams).
    pub fn get_input_stream_at(&self, _position: u64) -> Hresult {
        E_NOTIMPL
    }

    /// `GetOutputStreamAt`: a stub (also on closed streams).
    pub fn get_output_stream_at(&self, _position: u64) -> Hresult {
        E_NOTIMPL
    }

    /// `CloneStream`: a stub.
    pub fn clone_stream(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `FlushAsync`: checks closed state before returning the stub's `E_NOTIMPL`.
    pub fn flush(&self) -> Hresult {
        if self.closed {
            RO_E_CLOSED
        } else {
            E_NOTIMPL
        }
    }

    /// The `IInspectable` metadata accessors of the stream and its interfaces are stubs.
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `memory_stream_require_capacity`: grows to at least the requested size, 1.5 times the
    /// old capacity, or 0x1000, whichever is greatest. Newly allocated bytes are zeroed.
    fn require_capacity(&mut self, capacity: usize) -> Result<(), Hresult> {
        if capacity <= self.data.len() {
            return Ok(());
        }
        let growth = self.data.len().saturating_add(self.data.len() / 2);
        let capacity = capacity.max(growth).max(0x1000);
        self.data
            .try_reserve_exact(capacity - self.data.len())
            .map_err(|_| HRESULT_ERROR_DISK_FULL)?;
        self.data.resize(capacity, 0);
        Ok(())
    }
}
