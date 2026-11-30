use crate::StubException;

/// The active exports from `dlls/imm.dll16/imm.dll16.spec`, in spec order. Every entry is `stub`.
/// The commented-out ordinals 15, 160 and 161 are not exported.
pub const EXPORTS: [(u16, &str); 51] = [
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

/// The stub exception for an exported function name, or `None` if it is not exported.
///
/// Spec names are matched exactly, as the names are passed through to Wine's unimplemented-stub
/// helper. Ordinals are exposed in [`EXPORTS`]; lookups take the function name, not the ordinal.
pub fn export_stub(name: &str) -> Option<StubException> {
    EXPORTS.iter().find_map(|&(_, export_name)| {
        (export_name == name).then(|| crate::stub::imm_dll16_stub(export_name))
    })
}
