//! Checks for the source spec inventory and the x86-64 PE export table contract.

use super::*;
use std::collections::HashSet;

#[test]
fn spec_and_module_build_contract_are_complete() {
    assert_eq!(MODULE_NAME, "wdscore.dll");
    assert_eq!(
        (
            EXPORT_DECLARATIONS,
            STUB_DECLARATIONS,
            NAMED_EXPORT_DECLARATIONS,
            ORDINAL_ONLY_EXPORTS,
            ARCH_RESTRICTED_EXPORTS,
            BUILD_INPUTS,
        ),
        (93, 93, 93, 0, 0, 0)
    );
    assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);
    assert!(EXPORTS.iter().all(|export| export.arch.is_none()));
}

#[test]
fn spec_order_ordinals_and_names_are_unique_and_look_up_both_ways() {
    let mut names = HashSet::new();
    let mut ordinals = HashSet::new();

    for (index, export) in EXPORTS.iter().enumerate() {
        assert_eq!(export.ordinal, u16::try_from(index + 1).unwrap());
        assert!(
            names.insert(export.name),
            "duplicate export name: {}",
            export.name
        );
        assert!(
            ordinals.insert(export.ordinal),
            "duplicate ordinal: {}",
            export.ordinal
        );
        assert_eq!(find_export(export.name), Some(*export));
        assert_eq!(find_export_by_ordinal(export.ordinal), Some(*export));
    }

    assert_eq!(find_export_by_ordinal(0), None);
    assert_eq!(find_export_by_ordinal(94), None);
}

#[test]
fn every_named_export_is_unrestricted_across_architectures() {
    for export in EXPORTS {
        for arch in [Arch::Arm, Arch::I386, Arch::Win64] {
            assert_eq!(find_export_for_arch(export.name, arch), Some(export));
        }
    }
}

#[test]
fn name_lookup_is_exact_and_case_sensitive() {
    assert_eq!(find_export("WdsGetPointer").unwrap().ordinal, 1);
    assert_eq!(find_export("WdsValidBlackboard").unwrap().ordinal, 93);
    assert_eq!(find_export("wdsgetpointer"), None);
    assert_eq!(find_export("WdsGetPointer "), None);
    assert_eq!(find_export(""), None);
}

#[test]
fn makefile_native_preference_is_preserved() {
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--prefer-native"]);
    assert!(prefers_native());
}
