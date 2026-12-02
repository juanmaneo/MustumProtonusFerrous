//! Class-category dispatch and registry cleanup from `dlls/atl/atl.c`.

use crate::{Error, Guid, Registry, RootKey};

/// The two operations selected by an ATL category map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryKind {
    Implemented,
    Required,
}

/// A category entry. The slice ends where the C map's `iType == 0` terminator would be.
/// C type 1 is Implemented; all other nonzero C types must be mapped to Required.
pub struct CategoryMapEntry {
    pub kind: CategoryKind,
    pub catid: Guid,
}

/// Host operations behind ICatRegister. Failures use typed errors; all successful
/// HRESULTs (including S_FALSE) must be translated to `Ok(())`, as Wine uses FAILED.
pub trait CategoryManager {
    /// Ensure the component-category manager is available. The backend owns any COM
    /// activation, caching and reference counting; called even for a present empty map.
    fn initialize(&mut self) -> Result<(), Error>;

    /// Register/UnRegisterClassImplCategories for Implemented, or the corresponding
    /// ReqCategories method for Required. Wine passes exactly one CATID per call.
    fn set_category(
        &mut self,
        clsid: &Guid,
        catid: &Guid,
        kind: CategoryKind,
        register: bool,
    ) -> Result<(), Error>;
}

/// `AtlRegisterClassCategoriesHelper`, with COM and registry operations supplied by
/// the caller. No map means no effects. A present map initializes the manager, visits
/// entries in order, and stops at the first failure without rollback. After successful
/// unregistration, both category subkeys are deleted, ignoring deletion errors.
pub fn register_class_categories<R: Registry, C: CategoryManager>(
    registry: &mut R,
    categories: &mut C,
    clsid: &Guid,
    catmap: Option<&[CategoryMapEntry]>,
    register: bool,
) -> Result<(), Error> {
    let Some(entries) = catmap else {
        return Ok(());
    };
    categories.initialize()?;
    for entry in entries {
        categories.set_category(clsid, &entry.catid, entry.kind, register)?;
    }
    if !register {
        let root = registry.root(RootKey::ClassesRoot);
        let class = clsid.registry_string();
        for name in ["Implemented Categories", "Required Categories"] {
            let path: Vec<u16> = format!("CLSID\\{class}\\{name}").encode_utf16().collect();
            registry.delete_key(Some(root), &path);
        }
    }
    Ok(())
}
