//! Portable subset of Wine's `dlls/msvcp140_1/msvcp140_1.c`.
//!
//! This models the singleton resource identities and shared default-resource
//! exchange used by the seven exports in `msvcp140_1.spec`. Allocation itself,
//! aligned allocation, RTTI/vtables, and C++ exception raising remain host-side.

/// Callable export names in the order declared by Wine's `msvcp140_1.spec`.
pub const EXPORTS: [&str; 7] = [
    "_Aligned_get_default_resource",
    "_Aligned_new_delete_resource",
    "_Aligned_set_default_resource",
    "_Unaligned_get_default_resource",
    "_Unaligned_new_delete_resource",
    "_Unaligned_set_default_resource",
    "null_memory_resource",
];
/// The number of callable exports listed in `msvcp140_1.spec`.
pub const EXPORT_COUNT: usize = EXPORTS.len();
/// Minimum alignment used by `NEW_ALIGNMENT = 2 * sizeof(void*)` on this host.
pub const NEW_ALIGNMENT: usize = 2 * core::mem::size_of::<usize>();

/// The three singleton implementations returned by Wine's resource getters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource {
    Aligned,
    Unaligned,
    Null,
    Custom(usize),
}

/// State for the shared `default_resource` pointer in `msvcp140_1.c`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceState {
    default: Option<Resource>,
}

impl ResourceState {
    /// Gets the current custom resource, falling back to the aligned singleton.
    pub fn get_aligned(&self) -> Resource {
        self.default.unwrap_or(Resource::Aligned)
    }

    /// Gets the current custom resource, falling back to the unaligned singleton.
    pub fn get_unaligned(&self) -> Resource {
        self.default.unwrap_or(Resource::Unaligned)
    }

    /// Exchanges the shared default pointer and returns its previous effective value.
    pub fn set_aligned(&mut self, next: Option<Resource>) -> Resource {
        let previous = self.get_aligned();
        self.default = next;
        previous
    }

    /// Exchanges the shared default pointer and returns its previous effective value.
    pub fn set_unaligned(&mut self, next: Option<Resource>) -> Resource {
        let previous = self.get_unaligned();
        self.default = next;
        previous
    }
}

/// Allocation family chosen by the aligned resource's `do_allocate` method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allocation {
    Ordinary,
    OverAligned,
}

/// The aligned resource uses aligned new only above `NEW_ALIGNMENT`.
pub const fn aligned_allocation(alignment: usize, new_alignment: usize) -> Allocation {
    if alignment > new_alignment {
        Allocation::OverAligned
    } else {
        Allocation::Ordinary
    }
}

/// Unaligned and null resources reject unsupported aligned allocations.
pub const fn rejects_alignment(alignment: usize, new_alignment: usize) -> bool {
    alignment > new_alignment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_mapping_and_default_alignment_match_source_contract() {
        assert_eq!(
            EXPORTS,
            [
                "_Aligned_get_default_resource",
                "_Aligned_new_delete_resource",
                "_Aligned_set_default_resource",
                "_Unaligned_get_default_resource",
                "_Unaligned_new_delete_resource",
                "_Unaligned_set_default_resource",
                "null_memory_resource",
            ]
        );
        assert_eq!(EXPORT_COUNT, EXPORTS.len());
        assert_eq!(NEW_ALIGNMENT, 2 * core::mem::size_of::<usize>());
    }

    #[test]
    fn getters_return_distinct_singletons_until_a_shared_default_is_set() {
        let mut state = ResourceState::default();
        assert_eq!(state.get_aligned(), Resource::Aligned);
        assert_eq!(state.get_unaligned(), Resource::Unaligned);
        assert_eq!(
            state.set_aligned(Some(Resource::Custom(9))),
            Resource::Aligned
        );
        assert_eq!(state.get_aligned(), Resource::Custom(9));
        assert_eq!(state.get_unaligned(), Resource::Custom(9));
    }

    #[test]
    fn either_setter_exchanges_the_same_default_and_none_restores_fallbacks() {
        let mut state = ResourceState::default();
        assert_eq!(
            state.set_unaligned(Some(Resource::Null)),
            Resource::Unaligned
        );
        assert_eq!(state.set_aligned(None), Resource::Null);
        assert_eq!(state.get_aligned(), Resource::Aligned);
        assert_eq!(state.get_unaligned(), Resource::Unaligned);
    }

    #[test]
    fn aligned_resource_selects_new_variant_only_above_threshold() {
        assert_eq!(aligned_allocation(0, 16), Allocation::Ordinary);
        assert_eq!(aligned_allocation(16, 16), Allocation::Ordinary);
        assert_eq!(aligned_allocation(32, 16), Allocation::OverAligned);
    }

    #[test]
    fn unaligned_allocation_rejects_only_overaligned_requests() {
        assert!(!rejects_alignment(16, 16));
        assert!(rejects_alignment(32, 16));
    }
}
