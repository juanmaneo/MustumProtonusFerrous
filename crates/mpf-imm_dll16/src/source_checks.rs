//! Source-derived checks for the active `imm.dll16.spec` exports and stub exception model.

use super::*;

#[test]
fn export_table_matches_wine_11_22_spec_order() {
    // The commented-out #15, #160 and #161 lines are intentionally absent from this sequence.
    let expected = [
        (4, "IMMGETDEFAULTIMEWND"),
        (7, "IMMGETDESCRIPTIONA"),
        (8, "IMMGETIMEFILENAMEA"),
        (9, "IMMGETPROPERTY"),
        (11, "IMMINSTALLIMEA"),
        (17, "IMMISIME"),
        (25, "IMMGETHOTKEY"),
        (26, "IMMSETHOTKEY"),
        (27, "IMMSIMULATEHOTKEY"),
        (35, "IMMCREATECONTEXT"),
        (36, "IMMDESTROYCONTEXT"),
        (37, "IMMGETCONTEXT"),
        (38, "IMMRELEASECONTEXT"),
        (39, "IMMASSOCIATECONTEXT"),
        (41, "IMMASSOCIATECONTEXTEX"),
        (43, "IMMGETCOMPOSITIONSTRINGA"),
        (44, "IMMSETCOMPOSITIONSTRINGA"),
        (45, "IMMGETCANDIDATELISTCOUNTA"),
        (46, "IMMGETCANDIDATELISTA"),
        (47, "IMMGETGUIDELINEA"),
        (51, "IMMGETCONVERSIONSTATUS"),
        (52, "IMMSETCONVERSIONSTATUS"),
        (53, "IMMGETOPENSTATUS"),
        (54, "IMMSETOPENSTATUS"),
        (55, "IMMGETCOMPOSITIONFONTA"),
        (56, "IMMSETCOMPOSITIONFONTA"),
        (61, "IMMCONFIGUREIMEA"),
        (63, "IMMESCAPEA"),
        (64, "IMMGETCONVERSIONLISTA"),
        (65, "IMMNOTIFYIME"),
        (71, "IMMISUIMESSAGEA"),
        (72, "IMMGENERATEMESSAGE"),
        (73, "IMMGETVIRTUALKEY"),
        (87, "IMMGETSTATUSWINDOWPOS"),
        (88, "IMMSETSTATUSWINDOWPOS"),
        (89, "IMMGETCOMPOSITIONWINDOW"),
        (90, "IMMSETCOMPOSITIONWINDOW"),
        (91, "IMMGETCANDIDATEWINDOW"),
        (92, "IMMSETCANDIDATEWINDOW"),
        (95, "IMMUNINSTALLIMEA"),
        (110, "IMMLOCKIMC"),
        (111, "IMMUNLOCKIMC"),
        (112, "IMMGETIMCLOCKCOUNT"),
        (116, "IMMCREATEIMCC"),
        (117, "IMMDESTROYIMCC"),
        (118, "IMMLOCKIMCC"),
        (119, "IMMUNLOCKIMCC"),
        (120, "IMMGETIMCCLOCKCOUNT"),
        (121, "IMMRESIZEIMCC"),
        (122, "IMMGETIMCCSIZE"),
        (180, "IMMSYNCCONVERSION"),
    ];
    assert_eq!(EXPORTS, expected);
    assert!(EXPORTS.windows(2).all(|pair| pair[0].0 < pair[1].0));
}

#[test]
fn every_active_spec_export_resolves_to_its_stub_exception() {
    // Wine's spec declares every active entry as `stub`; the Makefile MODULE value is imm.dll16.
    for &(ordinal, name) in &EXPORTS {
        assert_eq!(
            export_stub(name),
            Some(StubException {
                code: 0x8000_0100,
                flags: 0x01,
                number_parameters: 2,
                module: "imm.dll16",
                function: name,
            }),
            "ordinal {ordinal} ({name})"
        );
    }
}

#[test]
fn commented_out_spec_entries_are_not_exports() {
    for name in [
        "___EXPORTEDSTUB",
        "FT_IMMFTHKTHKCONNECTIONDATA",
        "IMM32THKCONNECTIONDATASL",
    ] {
        assert_eq!(export_stub(name), None, "{name}");
    }
}

#[test]
fn lookup_is_exact_and_rejects_unknown_names() {
    for name in ["immgetproperty", "IMMGETPROPERTY ", "", "IMMGETPROPERTY16"] {
        assert_eq!(export_stub(name), None, "{name:?}");
    }
}

#[test]
fn exception_record_matches_wine_unimplemented_stub_source() {
    // Wine's helper sets EXCEPTION_WINE_STUB, EXCEPTION_NONCONTINUABLE and two string parameters.
    assert_eq!(EXCEPTION_WINE_STUB, 0x8000_0100);
    assert_eq!(EXCEPTION_NONCONTINUABLE, 0x01);
    assert_eq!(
        wine_spec_unimplemented_stub("sample.dll", "SampleExport"),
        StubException {
            code: EXCEPTION_WINE_STUB,
            flags: EXCEPTION_NONCONTINUABLE,
            number_parameters: 2,
            module: "sample.dll",
            function: "SampleExport",
        }
    );
}
