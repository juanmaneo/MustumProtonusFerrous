//! Safe bookkeeping for ATL 3.0 modules (`dlls/atl/atl30.c` and `atl.c`).
//! OS handles, heap acquisition and critical sections are not emulated. Callers supply
//! thread IDs and opaque object identities; exclusive Rust access serializes mutation.

use crate::Error;

pub type ObjectMain = fn(bool);
pub type TermFunc = fn(usize);

/// The value selected by `dlls/atl/Makefile.in` for `AtlGetVersion`.
pub const fn atl_version() -> u32 {
    0x0300
}

/// Portable state used by the ATL 3.0 module lifecycle and window-creation helpers.
/// This is not an ABI-compatible `_ATL_MODULEW`. Dropping it does not call `term`.
#[derive(Debug)]
pub struct Module {
    cb_size: u32,
    term_funcs: Vec<(TermFunc, usize)>,
    create_windows: Vec<(u32, usize)>,
}

impl Module {
    /// `FIELD_OFFSET(_ATL_MODULEW, dwAtlBuildVer)` for the host's 32/64-bit pointer width.
    pub const V1_SIZE: u32 = if cfg!(target_pointer_width = "64") {
        176
    } else {
        100
    };
    /// `sizeof(_ATL_MODULEW)` using Windows types (including 32-bit LONGs on Win64).
    pub const SIZE: u32 = if cfg!(target_pointer_width = "64") {
        240
    } else {
        132
    };

    /// `AtlModuleInit` size validation and object-main startup callbacks.
    /// The slice contains callbacks before the object map's null-CLSID terminator.
    /// V1 modules do not read or invoke object-main callbacks. Invalid sizes have no effects.
    pub fn init(cb_size: u32, object_mains: &[Option<ObjectMain>]) -> Result<Self, Error> {
        if cb_size != Self::V1_SIZE
            && cb_size != Self::SIZE
            && !(cfg!(target_pointer_width = "64") && cb_size == Self::SIZE + 8)
        {
            return Err(Error::InvalidArg);
        }
        let module = Self {
            cb_size,
            term_funcs: Vec::new(),
            create_windows: Vec::new(),
        };
        if cb_size > Self::V1_SIZE {
            for main in object_mains.iter().flatten() {
                main(true);
            }
        }
        Ok(module)
    }

    /// `AtlModuleAddTermFunc`: push a callback, except for V1 modules (a successful no-op).
    pub fn add_term_func(&mut self, callback: TermFunc, argument: usize) {
        if self.cb_size > Self::V1_SIZE {
            self.term_funcs.push((callback, argument));
        }
    }

    /// `AtlModuleTerm`: call termination callbacks newest first. Object-main callbacks
    /// are not called with FALSE. Unlike Wine's dangling list, the owned list is emptied,
    /// making repeated termination safe. The window-creation list is unaffected.
    pub fn term(&mut self) {
        while let Some((callback, argument)) = self.term_funcs.pop() {
            callback(argument);
        }
    }

    /// `AtlModuleAddCreateWndData`, with GetCurrentThreadId supplied by the caller.
    pub fn add_create_wnd_data(&mut self, thread_id: u32, this: usize) {
        self.create_windows.push((thread_id, this));
    }

    /// `AtlModuleExtractCreateWndData`: remove the newest matching thread's record,
    /// preserving all others. `Some(0)` distinguishes a stored NULL from no record.
    pub fn extract_create_wnd_data(&mut self, thread_id: u32) -> Option<usize> {
        let position = self
            .create_windows
            .iter()
            .rposition(|&(id, _)| id == thread_id)?;
        Some(self.create_windows.remove(position).1)
    }
}
