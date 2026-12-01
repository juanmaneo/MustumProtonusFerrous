//! The parts of `Windows.Storage.Streams.Buffer` (`dlls/wintypes/buffer.c`) that the memory
//! stream uses through `IBuffer` and `IBufferByteAccess`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::{Hresult, E_INVALIDARG, S_OK};

#[derive(Debug)]
struct BufferData {
    length: u32,
    data: Vec<u8>,
}

/// A reference to an `IBuffer`. Cloning it is `AddRef`: clones share the same buffer, and
/// [`Buffer::ptr_eq`] compares identities.
#[derive(Clone, Debug)]
pub struct Buffer(Rc<RefCell<BufferData>>);

impl Buffer {
    /// `IBufferFactory_Create`: a buffer of `capacity` bytes with length 0.
    pub fn new(capacity: u32) -> Self {
        let size = capacity as usize;
        Self(Rc::new(RefCell::new(BufferData {
            length: 0,
            data: vec![0; size],
        })))
    }

    /// Whether both references are to the same buffer.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// `IBuffer_get_Capacity`.
    pub fn capacity(&self) -> u32 {
        self.0.borrow().data.len() as u32
    }

    /// `IBuffer_get_Length`.
    pub fn length(&self) -> u32 {
        self.0.borrow().length
    }

    /// `IBuffer_put_Length`: `E_INVALIDARG` above the capacity.
    pub fn set_length(&self, value: u32) -> Hresult {
        if value > self.capacity() {
            return E_INVALIDARG;
        }
        self.0.borrow_mut().length = value;
        S_OK
    }

    /// A copy of all `capacity` bytes behind `IBufferByteAccess_Buffer`.
    pub fn data(&self) -> Vec<u8> {
        self.0.borrow().data.clone()
    }

    /// Copies `bytes` to the start of the data, as far as the capacity allows.
    pub fn write_data(&self, bytes: &[u8]) {
        let mut inner = self.0.borrow_mut();
        for (dst, src) in inner.data.iter_mut().zip(bytes) {
            *dst = *src;
        }
    }

    /// The first `length()` bytes, which is what `WriteAsync` stores.
    pub(crate) fn valid_bytes(&self) -> Vec<u8> {
        let inner = self.0.borrow();
        let length = inner.length as usize;
        inner.data.iter().take(length).copied().collect()
    }

    /// Stores `bytes` at the start and sets the length to their count, as `memory_stream_read`
    /// does with `memcpy` and `IBuffer_put_Length`. The caller keeps `bytes` within capacity.
    pub(crate) fn fill(&self, bytes: &[u8]) {
        self.write_data(bytes);
        let length = bytes.len() as u32;
        self.0.borrow_mut().length = length;
    }
}
