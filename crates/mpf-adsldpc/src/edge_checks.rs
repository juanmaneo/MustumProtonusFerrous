//! Edge-case tests for the ported adsldpc logic.
//!
//! These cover the stub record, the export table and the name lookup. Expectations that are not
//! oracle-derived say so in a comment.

use super::*;
use std::collections::HashSet;

#[test]
fn constants_are_pinned() {
    // Not oracle-derived: values from include/winternl.h and include/winnt.h.
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
}

#[test]
fn stub_record_carries_the_names_it_is_given() {
    // Not oracle-derived: the oracle only covers the adsldpc.dll module, so this checks that the
    // two arguments are stored unchanged for any other module and function.
    let record = wine_spec_unimplemented_stub("other.dll", "SomeExport");
    assert_eq!(
        record,
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            exception_record: ExceptionRecordPointer::Null,
            exception_address: ExceptionAddress::WineSpecUnimplementedStub,
            number_parameters: 2,
            module: "other.dll",
            function: "SomeExport",
        }
    );
}

#[test]
fn export_table_matches_the_spec_line_count() {
    // Not oracle-derived: counts taken from `grep -c '^@ stub' dlls/adsldpc/adsldpc.spec` (189
    // lines) and `grep -c -- '-arch=' dlls/adsldpc/adsldpc.spec` (21 lines, seven per architecture).
    assert_eq!(EXPORTS.len(), 189);
    assert_eq!(EXPORTS.iter().filter(|e| e.arch.is_some()).count(), 21);
    for arch in [Arch::Arm, Arch::I386, Arch::Win64] {
        assert_eq!(EXPORTS.iter().filter(|e| e.arch == Some(arch)).count(), 7);
    }
}

#[test]
fn export_names_are_unique() {
    // Not oracle-derived: each spec export name appears once in the table.
    let names: HashSet<&str> = EXPORTS.iter().map(|e| e.name).collect();
    assert_eq!(names.len(), EXPORTS.len());
}

#[test]
fn find_export_matches_exact_case_sensitive_names() {
    // Not oracle-derived: the found, found-with-arch and miss branches of the lookup.
    assert_eq!(
        find_export("ADSIPrint"),
        Some(StubExport {
            name: "ADSIPrint",
            arch: None,
        })
    );
    assert_eq!(
        find_export("?SetFSlashDisabler@CLexer@@QEAAXH@Z"),
        Some(StubExport {
            name: "?SetFSlashDisabler@CLexer@@QEAAXH@Z",
            arch: Some(Arch::Win64),
        })
    );
    assert_eq!(find_export("adsiprint"), None);
    assert_eq!(find_export("ADSIPrin"), None);
    assert_eq!(find_export("ADSIPrint "), None);
    assert_eq!(find_export(""), None);
}

#[test]
fn every_export_resolves_to_itself() {
    // Not oracle-derived: each table entry is found by its own name.
    for export in EXPORTS {
        assert_eq!(find_export(export.name), Some(export));
    }
}

#[test]
fn architecture_specific_exports_are_only_available_on_their_spec_arch() {
    // Wine adsldpc.spec assigns these CLexer constructor exports one per architecture.
    let exports = [
        ("??0CLexer@@QAA@XZ", Arch::Arm),
        ("??0CLexer@@QAE@XZ", Arch::I386),
        ("??0CLexer@@QEAA@XZ", Arch::Win64),
    ];

    for (name, available_arch) in exports {
        let export = find_export(name).expect("CLexer constructor is in adsldpc.spec");
        assert_eq!(export.arch, Some(available_arch));

        for target_arch in [Arch::Arm, Arch::I386, Arch::Win64] {
            assert_eq!(
                find_export_for_arch(name, target_arch),
                (target_arch == available_arch).then_some(export),
                "{name} on {target_arch:?}"
            );
        }
    }
}

#[test]
fn lexer_method_exports_follow_their_architecture_specific_decorations() {
    // Wine adsldpc.spec exposes each CLexer method under a different decorated name per arch.
    let methods = [
        (
            "?GetNextToken@CLexer@@QAAJPAGPAK@Z",
            "?GetNextToken@CLexer@@QAEJPAGPAK@Z",
            "?GetNextToken@CLexer@@QEAAJPEAGPEAK@Z",
        ),
        (
            "?InitializePath@CLexer@@QAAJPAG@Z",
            "?InitializePath@CLexer@@QAEJPAG@Z",
            "?InitializePath@CLexer@@QEAAJPEAG@Z",
        ),
    ];
    let architectures = [Arch::Arm, Arch::I386, Arch::Win64];

    for names in methods {
        for (index, name) in [names.0, names.1, names.2].into_iter().enumerate() {
            let matching_arch = architectures[index];
            assert_eq!(
                dispatch_export(name, matching_arch),
                Ok(wine_spec_unimplemented_stub("adsldpc.dll", name)),
                "{name} on {matching_arch:?}"
            );

            for other_arch in architectures {
                if other_arch != matching_arch {
                    assert!(
                        matches!(
                            dispatch_export(name, other_arch),
                            Err(DispatchError::UnsupportedArchitecture { required, requested, .. })
                                if required == matching_arch && requested == other_arch
                        ),
                        "{name} should be unavailable on {other_arch:?}"
                    );
                }
            }
        }
    }

    // Unlike the decorated CLexer methods, this ordinary spec export has no arch restriction.
    for arch in architectures {
        assert!(dispatch_export("LdapSearch", arch).is_ok());
    }
}

#[test]
fn unrestricted_exports_are_available_on_every_arch_and_missing_exports_stay_missing() {
    // ADSIPrint has no -arch= restriction in Wine adsldpc.spec.
    for target_arch in [Arch::Arm, Arch::I386, Arch::Win64] {
        assert_eq!(
            find_export_for_arch("ADSIPrint", target_arch),
            find_export("ADSIPrint")
        );
        assert_eq!(
            find_export_for_arch("NotAnAdsldpcExport", target_arch),
            None
        );
    }
}

#[test]
fn dispatch_returns_stub_exception_for_each_available_export() {
    for export in EXPORTS {
        for target_arch in [Arch::Arm, Arch::I386, Arch::Win64] {
            let restricted_to_other = export.arch.filter(|required| *required != target_arch);
            if let Some(required) = restricted_to_other {
                assert_eq!(
                    dispatch_export(export.name, target_arch),
                    Err(DispatchError::UnsupportedArchitecture {
                        name: export.name,
                        required,
                        requested: target_arch,
                    }),
                    "{} on {target_arch:?}",
                    export.name
                );
            } else {
                assert_eq!(
                    dispatch_export(export.name, target_arch),
                    Ok(wine_spec_unimplemented_stub("adsldpc.dll", export.name)),
                    "{} on {target_arch:?}",
                    export.name
                );
            }
        }
    }
}

#[test]
fn dispatch_distinguishes_unknown_exports_from_architecture_restrictions() {
    assert_eq!(
        dispatch_export("NotAnAdsldpcExport", Arch::I386),
        Err(DispatchError::UnknownExport {
            name: "NotAnAdsldpcExport"
        })
    );
    assert_eq!(
        dispatch_export("??0CLexer@@QAA@XZ", Arch::Win64),
        Err(DispatchError::UnsupportedArchitecture {
            name: "??0CLexer@@QAA@XZ",
            required: Arch::Arm,
            requested: Arch::Win64,
        })
    );
    assert_eq!(
        dispatch_ordinal(0, Arch::Win64),
        Err(DispatchError::UnknownOrdinal {
            ordinal: 0,
            requested: Arch::Win64,
        })
    );
    assert_eq!(
        dispatch_ordinal(176, Arch::Win64),
        Err(DispatchError::UnknownOrdinal {
            ordinal: 176,
            requested: Arch::Win64,
        })
    );
}

#[test]
fn implicit_ordinals_follow_architecture_filtered_spec_order() {
    for target_arch in [Arch::Arm, Arch::I386, Arch::Win64] {
        let available = EXPORTS
            .iter()
            .filter(|export| export.arch.is_none() || export.arch == Some(target_arch))
            .collect::<Vec<_>>();
        assert_eq!(available.len(), 175);

        for (index, export) in available.into_iter().enumerate() {
            let ordinal = u16::try_from(index + 1).expect("adsldpc ordinals fit in u16");
            assert_eq!(export_ordinal(export.name, target_arch), Some(ordinal));
            assert_eq!(find_export_by_ordinal(ordinal, target_arch), Some(*export));
            assert_eq!(
                dispatch_ordinal(ordinal, target_arch),
                dispatch_export(export.name, target_arch)
            );
        }

        assert_eq!(find_export_by_ordinal(0, target_arch), None);
        assert_eq!(find_export_by_ordinal(176, target_arch), None);
        assert_eq!(export_ordinal("??0CLexer@@QAA@XZ", Arch::Win64), None);
    }
}
