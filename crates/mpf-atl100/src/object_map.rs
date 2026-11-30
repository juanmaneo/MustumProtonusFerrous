/// `HRESULT` as a signed 32-bit Windows result.
pub type Hresult = i32;

/// `S_OK` from Wine's `include/winerror.h`.
pub const S_OK: Hresult = 0;
/// `E_FAIL` from Wine's `include/winerror.h`.
pub const E_FAIL: Hresult = 0x8000_4005_u32 as Hresult;
/// `E_INVALIDARG` from Wine's `include/winerror.h`.
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as Hresult;

fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// `GUID`, used for CLSIDs, IIDs, and CATIDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `HINSTANCE`; the portable model only passes it through to the type-library callback.
pub type HInstance = usize;

/// The fields read from `_ATL_CATMAP_ENTRY`. The category-map end marker is not represented;
/// a slice contains only entries visited before `_ATL_CATMAP_ENTRY_END`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatMapEntry {
    pub i_type: i32,
    pub pcatid: Guid,
}

/// The callbacks used by `AtlComModuleUnregisterServer` for one `_ATL_OBJMAP_ENTRY`.
pub struct UnregisterEntry {
    pub pclsid: Guid,
    pub get_category_map: fn() -> Option<&'static [CatMapEntry]>,
    pub update_registry: fn(bool) -> Hresult,
}

/// Callback result from `pfnGetClassObject(pfnCreateInstance, IID_IUnknown, ...)`.
pub type GetClassObject = fn() -> (Hresult, Option<usize>);

/// One classic (pre-ATL 11) `_ATL_OBJMAP_ENTRY` used by the ATL100 implementation.
///
/// `get_class_object` abstracts the class-object callback. `register_cookie` is the `dwRegister`
/// field. `release_factory` models the immediate `IUnknown_Release` after `CoRegisterClassObject`.
pub struct ClassObjectEntry {
    pub pclsid: Guid,
    pub get_class_object: Option<GetClassObject>,
    pub cached_factory: Option<usize>,
    pub register_cookie: u32,
    pub release_factory: fn(usize),
}

/// `AtlComModuleGetClassObject` for ATL100's `_ATL_VER < _ATL_VER_110` branch.
///
/// Entries are searched in order. A matching entry with a class-object callback lazily caches
/// the factory, then queries that factory for `riid`. A callback that returns a non-null factory
/// alongside a failing HRESULT still proceeds to `QueryInterface`, matching the C code's
/// `if (pCF)` check. No matching callback returns `CLASS_E_CLASSNOTAVAILABLE`.
pub fn atl_com_module_get_class_object(
    entries: &mut [Option<ClassObjectEntry>],
    clsid: &Guid,
    riid: &Guid,
    query_interface: fn(usize, &Guid) -> (Hresult, Option<usize>),
) -> (Hresult, Option<usize>) {
    atl_com_module_get_class_object_optional(Some(entries), clsid, riid, query_interface)
}

/// Nullable-module form of `AtlComModuleGetClassObject`, including the source's null check.
pub fn atl_com_module_get_class_object_optional(
    entries: Option<&mut [Option<ClassObjectEntry>]>,
    clsid: &Guid,
    riid: &Guid,
    query_interface: fn(usize, &Guid) -> (Hresult, Option<usize>),
) -> (Hresult, Option<usize>) {
    let Some(entries) = entries else {
        return (E_INVALIDARG, None);
    };

    for entry in entries.iter_mut().flatten() {
        if entry.pclsid != *clsid || entry.get_class_object.is_none() {
            continue;
        }

        let mut result = 0x8000_4002_u32 as Hresult; // E_NOINTERFACE
        if entry.cached_factory.is_none() {
            let (hr, factory) = (entry.get_class_object.unwrap())();
            result = hr;
            entry.cached_factory = factory;
        }

        if let Some(factory) = entry.cached_factory {
            return query_interface(factory, riid);
        }
        return (result, None);
    }

    (0x8004_0111_u32 as Hresult, None) // CLASS_E_CLASSNOTAVAILABLE
}

/// `AtlComModuleRegisterClassObjects` for ATL100's pre-ATL-11 object-map layout.
///
/// A missing entry or missing `pfnGetClassObject` is skipped. For each remaining entry the class
/// object is obtained, registered, and released before checking the registration HRESULT. The
/// first failed factory or registration call aborts the walk.
pub fn atl_com_module_register_class_objects(
    entries: &mut [Option<ClassObjectEntry>],
    context: u32,
    flags: u32,
    register_class_object: fn(&Guid, usize, u32, u32, &mut u32) -> Hresult,
) -> Hresult {
    atl_com_module_register_class_objects_optional(
        Some(entries),
        context,
        flags,
        register_class_object,
    )
}

/// Nullable-module form of `AtlComModuleRegisterClassObjects`.
pub fn atl_com_module_register_class_objects_optional(
    entries: Option<&mut [Option<ClassObjectEntry>]>,
    context: u32,
    flags: u32,
    register_class_object: fn(&Guid, usize, u32, u32, &mut u32) -> Hresult,
) -> Hresult {
    let Some(entries) = entries else {
        return E_INVALIDARG;
    };
    for entry in entries.iter_mut().flatten() {
        let Some(get_class_object) = entry.get_class_object else {
            continue;
        };
        let (hr, factory) = get_class_object();
        if failed(hr) {
            return hr;
        }

        if let Some(factory) = factory {
            let hr = register_class_object(
                &entry.pclsid,
                factory,
                context,
                flags,
                &mut entry.register_cookie,
            );
            (entry.release_factory)(factory);
            if failed(hr) {
                return hr;
            }
        }
    }
    S_OK
}

/// `AtlComModuleRevokeClassObjects` for ATL100's pre-ATL-11 object-map layout.
///
/// Every non-null entry is revoked, even if it has no class-object callback. The first failed
/// `CoRevokeClassObject` result is returned unchanged.
pub fn atl_com_module_revoke_class_objects(
    entries: &[Option<ClassObjectEntry>],
    revoke_class_object: fn(u32) -> Hresult,
) -> Hresult {
    atl_com_module_revoke_class_objects_optional(Some(entries), revoke_class_object)
}

/// Nullable-module form of `AtlComModuleRevokeClassObjects`.
pub fn atl_com_module_revoke_class_objects_optional(
    entries: Option<&[Option<ClassObjectEntry>]>,
    revoke_class_object: fn(u32) -> Hresult,
) -> Hresult {
    let Some(entries) = entries else {
        return E_INVALIDARG;
    };
    for entry in entries.iter().flatten() {
        let hr = revoke_class_object(entry.register_cookie);
        if failed(hr) {
            return hr;
        }
    }
    S_OK
}

/// `AtlComModuleUnregisterServer`'s portable object-map walk.
///
/// Wine first unregisters each category map (`reg = FALSE`), then calls the entry's registry
/// update function with `FALSE`. It filters by CLSID when requested, aborts on the first failed
/// callback, and invokes `unregister_type_lib` only after all entries succeed when requested.
pub fn atl_com_module_unregister_server(
    entries: &[Option<UnregisterEntry>],
    hinst_type_lib: HInstance,
    unregister_type_lib: bool,
    clsid: Option<&Guid>,
    register_class_categories: fn(&Guid, &[CatMapEntry], bool) -> Hresult,
    unregister_type_lib_fn: fn(HInstance) -> Hresult,
) -> Hresult {
    atl_com_module_unregister_server_optional(
        Some(entries),
        hinst_type_lib,
        unregister_type_lib,
        clsid,
        register_class_categories,
        unregister_type_lib_fn,
    )
}

/// Nullable-module form of `AtlComModuleUnregisterServer`.
pub fn atl_com_module_unregister_server_optional(
    entries: Option<&[Option<UnregisterEntry>]>,
    hinst_type_lib: HInstance,
    unregister_type_lib: bool,
    clsid: Option<&Guid>,
    register_class_categories: fn(&Guid, &[CatMapEntry], bool) -> Hresult,
    unregister_type_lib_fn: fn(HInstance) -> Hresult,
) -> Hresult {
    let Some(entries) = entries else {
        return E_INVALIDARG;
    };
    for entry in entries.iter().flatten() {
        if clsid.is_some_and(|clsid| *clsid != entry.pclsid) {
            continue;
        }

        if let Some(catmap) = (entry.get_category_map)() {
            let hr = register_class_categories(&entry.pclsid, catmap, false);
            if failed(hr) {
                return hr;
            }
        }

        let hr = (entry.update_registry)(false);
        if failed(hr) {
            return hr;
        }
    }

    if unregister_type_lib {
        let hr = unregister_type_lib_fn(hinst_type_lib);
        if failed(hr) {
            return hr;
        }
    }
    S_OK
}
