//! Oracle-derived export metadata from the Wine 11.22 normaliz.dll PE tables.

use mpf_normaliz::{
    decorated_name, find_export, find_export_by_ordinal, forward_target, forward_target_by_ordinal,
    forwarder, forwarder_by_ordinal, hint, ordinal, EXPORTS, ORDINAL_BASE,
};

const ORACLE: [(&str, u16, u16); 5] = [
    ("IdnToAscii", 1, 0),
    ("IdnToNameprepUnicode", 2, 1),
    ("IdnToUnicode", 3, 2),
    ("IsNormalizedString", 4, 3),
    ("NormalizeString", 5, 4),
];

#[test]
fn ordinal_base_matches_winebuild_default() {
    assert_eq!(
        ORDINAL_BASE, 1,
        "winebuild starts from ordinal 1 by default"
    );
}

#[test]
fn export_ordinals_and_hints_match_wine_oracle() {
    for (name, expected_ordinal, expected_hint) in ORACLE {
        assert_eq!(ordinal(name), Some(expected_ordinal), "ordinal of {name}");
        assert_eq!(hint(name), Some(expected_hint), "hint of {name}");
    }
}

#[test]
fn unknown_exports_have_no_metadata() {
    assert_eq!(ordinal("NoSuchExport"), None, "unknown name has no ordinal");
    assert_eq!(hint("idntoascii"), None, "lookup is case-sensitive");
    assert_eq!(decorated_name(""), None, "empty name is not exported");
    assert_eq!(forward_target("NoSuchExport"), None);
    assert_eq!(forwarder("NoSuchExport"), None);
}

#[test]
fn i386_stdcall_names_include_the_oracle_stack_size() {
    assert_eq!(
        decorated_name("IdnToAscii").as_deref(),
        Some("IdnToAscii@20")
    );
    assert_eq!(
        decorated_name("IsNormalizedString").as_deref(),
        Some("IsNormalizedString@12")
    );
}

#[test]
fn every_export_gets_a_decorated_name() {
    for export in EXPORTS {
        let decorated = decorated_name(export.name).expect("export should have a decorated name");
        assert!(
            decorated.starts_with(export.name),
            "decorated name preserves the export name"
        );
    }
}

#[test]
fn ordinal_lookup_matches_named_exports() {
    for (name, expected_ordinal, _) in ORACLE {
        assert_eq!(
            find_export_by_ordinal(expected_ordinal),
            find_export(name),
            "export at ordinal {expected_ordinal}"
        );
    }
}

#[test]
fn unassigned_ordinals_have_no_export() {
    for ordinal in [0, 6, u16::MAX] {
        assert_eq!(
            find_export_by_ordinal(ordinal),
            None,
            "ordinal {ordinal} is unassigned"
        );
        assert_eq!(forward_target_by_ordinal(ordinal), None);
        assert_eq!(forwarder_by_ordinal(ordinal), None);
    }
}
