/// `HRESULT`.
pub type Hresult = i32;
/// `S_OK` from `include/winerror.h`.
pub const S_OK: Hresult = 0;

/// The `FAILED` macro tests the sign bit of an `HRESULT`.
pub fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// The 16-byte value used by `CLSID` and `CATID`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `HINSTANCE` holding the type library.
pub type HInstance = usize;

/// Portable representation of `_ATL_CATMAP_ENTRY`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatMapEntry {
    pub i_type: i32,
    pub catid: Guid,
}

/// Fields consumed from `_ATL_OBJMAP_ENTRY` by `AtlComModuleUnregisterServer`.
pub struct ObjMapEntry {
    pub clsid: Guid,
    /// Corresponds to `pfnUpdateRegistry`; ATL passes the requested register/unregister flag.
    pub update_registry: fn(bool) -> Hresult,
    /// Corresponds to `pfnGetCategoryMap`; `None` is a NULL category map.
    pub get_category_map: fn() -> Option<&'static [CatMapEntry]>,
}

/// Port of Wine's `AtlComModuleUnregisterServer` object-map walk.
///
/// The unregister direction deliberately differs from registration: ATL removes category
/// registrations before calling `pfnUpdateRegistry(FALSE)`. If requested, type-library
/// unregistration runs after all selected object entries. `unregister_type_lib_fn` represents the
/// `AtlLoadTypeLib` / `UnRegisterTypeLib` sequence in Wine's implementation.
pub fn atl_com_module_unregister_server(
    obj_map: &[Option<ObjMapEntry>],
    hinst_type_lib: HInstance,
    unregister_type_lib: bool,
    clsid: Option<&Guid>,
    unregister_class_categories: fn(&Guid, &[CatMapEntry], bool) -> Hresult,
    unregister_type_lib_fn: fn(HInstance) -> Hresult,
) -> Hresult {
    for entry in obj_map.iter().flatten() {
        if clsid.is_some_and(|filter| *filter != entry.clsid) {
            continue;
        }

        if let Some(categories) = (entry.get_category_map)() {
            let hr = unregister_class_categories(&entry.clsid, categories, false);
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
