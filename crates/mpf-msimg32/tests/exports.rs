//! `msimg32.spec` export table through the public API.

use mpf_msimg32::{explicit_export_ordinal, export_by_ordinal, export_kind, ExportKind, EXPORTS};

#[test]
fn ordinal_lookup_matches_wine_assigned_exports() {
    for (ordinal, name, kind) in [
        (1, "vSetDdrawflag", ExportKind::CFunction),
        (2, "AlphaBlend", forward("GdiAlphaBlend")),
        (
            3,
            "DllInitialize",
            ExportKind::Private {
                implementation: "DllMain",
            },
        ),
        (4, "GradientFill", forward("GdiGradientFill")),
        (5, "TransparentBlt", forward("GdiTransparentBlt")),
    ] {
        assert_eq!(
            export_by_ordinal(ordinal),
            Some((name, kind)),
            "ordinal {ordinal} should resolve to {name}"
        );
    }
    for ordinal in [0, 6, u16::MAX] {
        assert_eq!(
            export_by_ordinal(ordinal),
            None,
            "ordinal {ordinal} should not resolve"
        );
    }
}

fn forward(function: &'static str) -> ExportKind {
    ExportKind::Forward {
        module: "gdi32",
        function,
    }
}

#[test]
fn table_matches_spec_order() {
    assert_eq!(
        EXPORTS,
        [
            ("vSetDdrawflag", ExportKind::CFunction),
            ("AlphaBlend", forward("GdiAlphaBlend")),
            (
                "DllInitialize",
                ExportKind::Private {
                    implementation: "DllMain"
                }
            ),
            ("GradientFill", forward("GdiGradientFill")),
            ("TransparentBlt", forward("GdiTransparentBlt")),
        ]
    );
}

#[test]
fn lookup_is_exact_and_case_sensitive() {
    assert_eq!(export_kind("vSetDdrawflag"), Some(ExportKind::CFunction));
    assert_eq!(export_kind("AlphaBlend"), Some(forward("GdiAlphaBlend")));
    for name in ["vsetddrawflag", "AlphaBlend ", "MergeFontPackage", ""] {
        assert_eq!(export_kind(name), None, "{name:?} must not be exported");
    }
}

#[test]
fn vset_ddrawflag_has_explicit_ordinal_one() {
    // Spec line: `1 stdcall vSetDdrawflag()`. Wine's GetProcAddress((LPCSTR)1) reaches it live.
    assert_eq!(explicit_export_ordinal("vSetDdrawflag"), Some(1));
}

#[test]
fn other_exports_have_no_explicit_ordinal() {
    // Spec lines with `@` take automatic ordinals, which this table does not model.
    for name in [
        "AlphaBlend",
        "DllInitialize",
        "GradientFill",
        "TransparentBlt",
        "vsetddrawflag",
        "",
    ] {
        assert_eq!(
            explicit_export_ordinal(name),
            None,
            "{name:?} has no explicit ordinal"
        );
    }
}
