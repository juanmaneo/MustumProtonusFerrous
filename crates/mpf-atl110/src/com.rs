/// `HRESULT`, represented with the same signed 32-bit success/failure convention as Windows.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as Hresult;
pub const E_NOINTERFACE: Hresult = 0x8000_4002_u32 as Hresult;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as Hresult;

fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// `GUID`, used for class and interface identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// The non-terminator portion of `_ATL_CATMAP_ENTRY`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatMapEntry {
    pub i_type: i32,
    pub category: Guid,
}

/// The fields read or updated by Wine's ATL 110 `_ATL_OBJMAP_ENTRY_EX` walks.
///
/// `get_class_object` and `create_instance` are opaque nonzero tokens for the corresponding C
/// function pointers. Keeping them opaque lets a [`ComRuntime`] implement the actual COM calls
/// without fabricating native function pointers in portable Rust.
pub struct ObjMapEntry {
    pub class_id: Guid,
    pub get_class_object: Option<usize>,
    pub create_instance: usize,
    pub cached_class_factory: Option<usize>,
    pub registration_cookie: u32,
    pub update_registry: fn(bool) -> Hresult,
    pub get_category_map: fn() -> Option<&'static [CatMapEntry]>,
}

impl ObjMapEntry {
    pub fn new(
        class_id: Guid,
        get_class_object: Option<usize>,
        create_instance: usize,
        update_registry: fn(bool) -> Hresult,
        get_category_map: fn() -> Option<&'static [CatMapEntry]>,
    ) -> Self {
        Self {
            class_id,
            get_class_object,
            create_instance,
            cached_class_factory: None,
            registration_cookie: 0,
            update_registry,
            get_category_map,
        }
    }
}

/// Operations performed by Wine's COM and category-manager call sites.
///
/// The methods correspond to the calls in `atl.c`; returning HRESULTs and opaque interface handles
/// makes call order and early-return behavior observable in source-derived tests.
pub trait ComRuntime {
    /// Calls an entry's `pfnGetClassObject(pfnCreateInstance, iid, ...)`.
    fn create_class_factory(
        &mut self,
        get_class_object: usize,
        create_instance: usize,
        iid: &Guid,
    ) -> (Hresult, Option<usize>);

    fn query_interface(&mut self, unknown: usize, iid: &Guid) -> (Hresult, Option<usize>);

    fn register_class_object(
        &mut self,
        class_id: &Guid,
        class_factory: usize,
        context: u32,
        flags: u32,
    ) -> (Hresult, u32);

    fn revoke_class_object(&mut self, registration_cookie: u32) -> Hresult;

    fn register_class_categories(
        &mut self,
        class_id: &Guid,
        categories: &[CatMapEntry],
        register: bool,
    ) -> Hresult;

    fn unregister_type_library(&mut self, module_instance: usize) -> Hresult;

    fn release(&mut self, unknown: usize);
}

/// Wine 11.22's ATL 110 `AtlComModuleGetClassObject`.
///
/// It searches the half-open object-map range, lazily fills the entry's shared `pCache->pCF`, then
/// queries that cached factory for `iid`. A non-matching or NULL map entry is skipped.
pub fn atl_com_module_get_class_object(
    object_map: &mut [Option<ObjMapEntry>],
    class_id: &Guid,
    iid: &Guid,
    runtime: &mut impl ComRuntime,
) -> (Hresult, Option<usize>) {
    for entry in object_map.iter_mut().flatten() {
        if entry.class_id != *class_id || entry.get_class_object.is_none() {
            continue;
        }

        if entry.cached_class_factory.is_none() {
            let (hr, factory) = runtime.create_class_factory(
                entry.get_class_object.expect("checked above"),
                entry.create_instance,
                &IID_IUNKNOWN,
            );
            entry.cached_class_factory = factory;
            if entry.cached_class_factory.is_none() {
                return (hr, None);
            }
        }

        return runtime.query_interface(entry.cached_class_factory.unwrap(), iid);
    }

    (CLASS_E_CLASSNOTAVAILABLE, None)
}

/// Wine 11.22's ATL 110 `AtlComModuleRegisterClassObjects`.
///
/// For each non-NULL entry with `pfnGetClassObject`, the function creates a temporary class
/// factory, registers it, releases it even when registration fails, and saves the returned cookie
/// in that entry's cache. The first failed HRESULT stops the walk.
pub fn atl_com_module_register_class_objects(
    object_map: &mut [Option<ObjMapEntry>],
    context: u32,
    flags: u32,
    runtime: &mut impl ComRuntime,
) -> Hresult {
    let mut registered_any = false;

    for entry in object_map.iter_mut().flatten() {
        let Some(get_class_object) = entry.get_class_object else {
            continue;
        };

        let (hr, class_factory) =
            runtime.create_class_factory(get_class_object, entry.create_instance, &IID_IUNKNOWN);
        if failed(hr) {
            return hr;
        }
        let Some(class_factory) = class_factory else {
            // The C code assumes a successful creator always supplies the interface pointer.
            // Make that invalid native state deterministic for callers of the safe port.
            return E_FAIL;
        };

        let (hr, cookie) =
            runtime.register_class_object(&entry.class_id, class_factory, context, flags);
        runtime.release(class_factory);
        if failed(hr) {
            return hr;
        }
        entry.registration_cookie = cookie;
        registered_any = true;
    }

    if registered_any {
        S_OK
    } else {
        S_FALSE
    }
}

/// Wine 11.22's ATL 110 `AtlComModuleRevokeClassObjects`.
///
/// Every non-NULL map entry is revoked, including entries without a class-object creator. The
/// first failed HRESULT is returned unchanged.
pub fn atl_com_module_revoke_class_objects(
    object_map: &[Option<ObjMapEntry>],
    runtime: &mut impl ComRuntime,
) -> Hresult {
    for entry in object_map.iter().flatten() {
        let hr = runtime.revoke_class_object(entry.registration_cookie);
        if failed(hr) {
            return hr;
        }
    }
    S_OK
}

/// Wine 11.22's ATL 110 `AtlComModuleUnregisterServer` walk.
///
/// For matching non-NULL entries it unregisters category mappings first, then calls
/// `pfnUpdateRegistry(FALSE)`. If requested, type-library unregister runs after the object map.
pub fn atl_com_module_unregister_server(
    object_map: &[Option<ObjMapEntry>],
    module_instance: usize,
    unregister_type_library: bool,
    class_id: Option<&Guid>,
    runtime: &mut impl ComRuntime,
) -> Hresult {
    for entry in object_map.iter().flatten() {
        if class_id.is_some_and(|class_id| entry.class_id != *class_id) {
            continue;
        }

        if let Some(categories) = (entry.get_category_map)() {
            let hr = runtime.register_class_categories(&entry.class_id, categories, false);
            if failed(hr) {
                return hr;
            }
        }

        let hr = (entry.update_registry)(false);
        if failed(hr) {
            return hr;
        }
    }

    if unregister_type_library {
        let hr = runtime.unregister_type_library(module_instance);
        if failed(hr) {
            return hr;
        }
    }

    S_OK
}
