//! HRESULT values and wrapping, atomic `LONG` reference counts used by the COM objects.

use std::sync::atomic::{AtomicI32, Ordering};

/// Windows `HRESULT`.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;
pub const E_OUTOFMEMORY: Hresult = 0x8007_000e_u32 as i32;
pub const CLASS_E_NOAGGREGATION: Hresult = 0x8004_0110_u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;

/// Native Wine uses interlocked `LONG` increments/decrements; atomic arithmetic wraps at 32 bits.
pub struct RefCount(AtomicI32);

impl RefCount {
    pub(crate) fn new(value: i32) -> Self {
        Self(AtomicI32::new(value))
    }

    pub(crate) fn add_ref(&self) -> u32 {
        self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u32
    }

    pub(crate) fn release(&self) -> u32 {
        self.0.fetch_sub(1, Ordering::SeqCst).wrapping_sub(1) as u32
    }
}
