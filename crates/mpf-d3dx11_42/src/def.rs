//! winebuild `.def` output for the d3dx11_42 spec.

use super::{Export, EXPORTS, MODULE_NAME};

const SPEC_FILE_PATH: &str = "target/wine/dlls/d3dx11_42/d3dx11_42.spec";

/// Wine PE targets used when generating the import definition file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    I386,
    X86_64,
    Arm,
    Arm64,
}

impl Cpu {
    fn decorates_stdcall(self) -> bool {
        self == Self::I386
    }
}

/// Generates one named-export row from the Wine model for `cpu`.
pub fn def_line(export: &Export, cpu: Cpu) -> String {
    let decoration = if cpu.decorates_stdcall() {
        format!("@{}", export.stack_bytes())
    } else {
        String::new()
    };

    let private = if export.private { " PRIVATE" } else { "" };
    format!(
        "  {}{} @{}{}",
        export.name, decoration, export.ordinal, private
    )
}

/// Generates the complete `.def` output from the Rust model for `cpu`.
pub fn def_file(cpu: Cpu) -> String {
    let mut output = format!(
        "; File generated automatically from {SPEC_FILE_PATH}; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        output.push_str(&def_line(&export, cpu));
        output.push('\n');
    }
    output
}
