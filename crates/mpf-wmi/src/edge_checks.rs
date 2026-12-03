use super::*;

#[test]
fn every_spec_declaration_is_a_unique_advapi32_forwarder() {
    assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);

    let mut names = std::collections::BTreeSet::new();
    let mut ordinals = std::collections::BTreeSet::new();
    for (index, export) in EXPORTS.iter().enumerate() {
        assert!(
            names.insert(export.name),
            "duplicate export name: {}",
            export.name
        );
        assert!(
            ordinals.insert(export.ordinal),
            "duplicate export ordinal: {}",
            export.ordinal
        );
        assert_eq!(export.ordinal, (index + 1) as u16, "{}", export.name);
        assert_eq!(export.forward, format!("advapi32.{}", export.name));
        assert_eq!(export_by_name(export.name), Some(export));
        assert_eq!(export_by_ordinal(export.ordinal), Some(export));
        assert_eq!(
            resolve_export(export.name),
            Some(ForwardTarget {
                dll: "advapi32",
                symbol: export.name,
            })
        );
        assert_eq!(
            resolve_export_by_ordinal(export.ordinal),
            Some(ForwardTarget {
                dll: "advapi32",
                symbol: export.name,
            })
        );
    }
}

#[test]
fn name_and_ordinal_lookups_reject_unknown_exports() {
    for name in ["", "closetrace", "WmiCloseBlock ", "NotARealWmiExport"] {
        assert_eq!(
            export_by_name(name),
            None,
            "unexpected name lookup: {name:?}"
        );
        assert_eq!(
            resolve_export(name),
            None,
            "unexpected alias lookup: {name:?}"
        );
    }

    for ordinal in [0, 46, u16::MAX] {
        assert_eq!(export_by_ordinal(ordinal), None);
        assert_eq!(resolve_export_by_ordinal(ordinal), None);
    }
}

#[test]
fn spec_argument_tokens_and_ret64_flags_are_preserved() {
    assert_eq!(
        export_by_name("ControlTraceA").unwrap().args,
        "int64 str ptr long"
    );
    assert_eq!(
        export_by_name("ControlTraceW").unwrap().args,
        "int64 wstr ptr long"
    );
    assert_eq!(export_by_name("WmiCloseBlock").unwrap().args, "");

    let ret64: Vec<_> = EXPORTS
        .iter()
        .filter(|export| export.ret64)
        .map(|export| export.name)
        .collect();
    assert_eq!(ret64, ["GetTraceLoggerHandle", "OpenTraceA", "OpenTraceW"]);
}
