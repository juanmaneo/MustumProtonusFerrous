//! Safe bookkeeping for ATL 3.0 modules (`dlls/atl/atl30.c` and `atl.c`).
//! OS handles, heap acquisition and critical sections are not emulated. Callers supply
//! thread IDs and opaque object identities; exclusive Rust access serializes mutation.

use crate::{CategoryMapEntry, Error, Guid};

pub type ObjectMain = fn(bool);
pub type TermFunc = fn(usize);

/// One `_ATL_OBJMAP_ENTRYW` row: the class, its registration callback and its category map.
pub struct ObjectMapEntry<'a> {
    /// `pclsid`.
    pub clsid: Guid,
    /// `pfnUpdateRegistry`. The server walk calls it with `true` to register.
    pub update_registry: fn(bool) -> Result<(), Error>,
    /// The map returned by `pfnGetCategoryMap`; `None` means no categories.
    pub category_map: Option<&'a [CategoryMapEntry]>,
}

/// Host operations that the server walk delegates to. The host owns the registry, the
/// category manager and the module's type library instance (`m_hInstTypeLib`).
pub trait ServerHost {
    /// `AtlRegisterClassCategoriesHelper(clsid, catmap, TRUE)`.
    fn register_class_categories(
        &mut self,
        clsid: &Guid,
        catmap: &[CategoryMapEntry],
    ) -> Result<(), Error>;

    /// `AtlRegisterTypeLib(m_hInstTypeLib, index)`. `None` registers the whole library.
    fn register_type_lib(&mut self, index: Option<&[u16]>) -> Result<(), Error>;
}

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
    ///
    /// # Errors
    /// `Error::InvalidArg` when `cb_size` is neither V1, the current size, nor (on 64-bit)
    /// the current size plus one pointer.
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

    /// `AtlModuleRegisterServer`: registers each object whose CLSID matches `clsid` (all
    /// objects for `None`), then its categories when the module is not V1, then the type
    /// library when `register_type_lib` is set. The first failure stops the walk, and
    /// nothing already registered is rolled back.
    ///
    /// # Errors
    /// The first error from an object's registration callback or from the host.
    pub fn register_server<H: ServerHost>(
        &self,
        host: &mut H,
        objects: &[ObjectMapEntry<'_>],
        clsid: Option<&Guid>,
        register_type_lib: bool,
    ) -> Result<(), Error> {
        for entry in objects
            .iter()
            .filter(|entry| clsid.is_none_or(|wanted| *wanted == entry.clsid))
        {
            (entry.update_registry)(true)?;
            let catmap = if self.cb_size > Self::V1_SIZE {
                entry.category_map
            } else {
                None
            };
            if let Some(catmap) = catmap {
                host.register_class_categories(&entry.clsid, catmap)?;
            }
        }
        if register_type_lib {
            host.register_type_lib(None)?;
        }
        Ok(())
    }

    /// `AtlModuleRegisterTypeLib`: registers the module's type library, or the given index.
    ///
    /// # Errors
    /// Whatever the host's type-library registration reports.
    pub fn register_type_lib<H: ServerHost>(
        &self,
        host: &mut H,
        index: Option<&[u16]>,
    ) -> Result<(), Error> {
        host.register_type_lib(index)
    }

    /// `AtlModuleUnregisterServer`. Wine stubs it (FIXME) and returns E_FAIL without touching
    /// the registry; the port keeps that result and takes no arguments.
    ///
    /// # Errors
    /// Always `Error::Fail`, as in Wine.
    pub fn unregister_server(&self) -> Result<(), Error> {
        Err(Error::Fail)
    }

    /// `AtlModuleUnregisterServerEx`. Wine stubs it (FIXME) and returns S_OK without
    /// unregistering anything.
    pub fn unregister_server_ex(&self) -> Result<(), Error> {
        Ok(())
    }

    /// `AtlModuleRevokeClassObjects`. Wine stubs it (FIXME) and returns E_FAIL.
    ///
    /// # Errors
    /// Always `Error::Fail`, as in Wine.
    pub fn revoke_class_objects(&self) -> Result<(), Error> {
        Err(Error::Fail)
    }
}
