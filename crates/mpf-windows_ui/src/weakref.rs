//! The control-block state transitions in `weakref.c`, without atomics or allocation.
use crate::{uisettings::UiSettings, uisettings::UiSettingsInterface, Hresult, Iid, E_NOINTERFACE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeakReference {
    strong: u32,
    weak: u32,
}

impl Default for WeakReference {
    fn default() -> Self {
        Self::new()
    }
}

impl WeakReference {
    pub fn new() -> Self {
        Self { strong: 1, weak: 1 }
    }
    pub fn strong_count(&self) -> u32 {
        self.strong
    }
    pub fn weak_count(&self) -> u32 {
        self.weak
    }
    pub fn strong_add_ref(&mut self) -> u32 {
        self.strong = self.strong.wrapping_add(1);
        self.strong
    }
    pub fn strong_release(&mut self) -> u32 {
        self.strong = self.strong.wrapping_sub(1);
        if self.strong == 0 {
            self.weak_release();
        }
        self.strong
    }
    pub fn weak_add_ref(&mut self) -> u32 {
        self.weak = self.weak.wrapping_add(1);
        self.weak
    }
    pub fn weak_release(&mut self) -> u32 {
        self.weak = self.weak.wrapping_sub(1);
        self.weak
    }
    pub fn query_interface(&mut self, iid: Iid) -> Result<(), Hresult> {
        match iid {
            Iid::IUnknown | Iid::IWeakReference => {
                self.weak_add_ref();
                Ok(())
            }
            _ => Err(E_NOINTERFACE),
        }
    }
    /// `Resolve`: an expired object returns success with NULL; a successful QI retains one strong ref.
    pub fn resolve(&mut self, iid: Iid) -> Result<Option<UiSettingsInterface>, Hresult> {
        if self.strong == 0 {
            return Ok(None);
        }
        self.strong_add_ref();
        let result = UiSettings::query_interface(iid);
        if result.is_ok() {
            self.strong_add_ref();
        }
        self.strong_release();
        result.map(Some)
    }
}
