//! HRESULT values and wrapping `LONG` reference counts used by the COM objects.

/// Windows `HRESULT`.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as i32;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as i32;
pub const E_OUTOFMEMORY: Hresult = 0x8007_000e_u32 as i32;
pub const CLASS_E_NOAGGREGATION: Hresult = 0x8004_0110_u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;

/// Native Wine uses interlocked `LONG` increments/decrements; arithmetic wraps at 32 bits here.
#[derive(Debug, PartialEq, Eq)]
pub struct RefCount(i32);

impl RefCount {
    pub(crate) fn new(value: i32) -> Self {
        Self(value)
    }

    pub(crate) fn add_ref(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(1);
        self.0 as u32
    }

    pub(crate) fn release(&mut self) -> u32 {
        self.0 = self.0.wrapping_sub(1);
        self.0 as u32
    }
}
