//! winebuild `.def` output for `dlls/msvcp140_codecvt_ids/msvcp140_codecvt_ids.spec`.

use super::{LocaleIdExport, EXPORTS, MODULE_NAME};

const SPEC_FILE_PATH: &str = "target/wine/dlls/msvcp140_codecvt_ids/msvcp140_codecvt_ids.spec";

/// Wine PE targets accepted by `winebuild --def`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    I386,
    X86_64,
    Arm,
    Arm64,
}

/// Generates a named data-export row. This spec's extern rows are architecture-independent.
pub fn def_line(export: &LocaleIdExport, _cpu: Cpu) -> String {
    format!(
        "  {}={} @{} DATA",
        export.name, export.symbol, export.ordinal
    )
}

/// Generates the complete `.def` output from the Rust model.
pub fn def_file(_cpu: Cpu) -> String {
    let mut output = format!(
        "; File generated automatically from {SPEC_FILE_PATH}; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        output.push_str(&def_line(&export, Cpu::X86_64));
        output.push('\n');
    }
    output
}
