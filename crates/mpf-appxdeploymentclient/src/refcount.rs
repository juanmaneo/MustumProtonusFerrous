//! The `LONG ref` shared by `struct package_manager` and `package_manager_statics`.

use std::sync::atomic::{AtomicI32, Ordering};

/// `InterlockedIncrement` and `InterlockedDecrement` wrap on overflow. `AddRef` and `Release`
/// return the new value as a `ULONG`, so a count below zero reads back as a large unsigned value.
#[derive(Debug)]
pub(crate) struct RefCount(AtomicI32);

impl RefCount {
    /// The reference held by a freshly activated object or by the static factory.
    pub(crate) fn initial() -> Self {
        Self(AtomicI32::new(1))
    }

    pub(crate) fn get(&self) -> i32 {
        self.0.load(Ordering::SeqCst)
    }

    pub(crate) fn add_ref(&self) -> u32 {
        self.0.fetch_add(1, Ordering::SeqCst).wrapping_add(1) as u32
    }

    pub(crate) fn release(&self) -> u32 {
        self.0.fetch_sub(1, Ordering::SeqCst).wrapping_sub(1) as u32
    }
}
