//! winebuild `.def` output for `dlls/softpub/softpub.spec`.

use super::{Export, ExportKind, EXPORTS};

const SPEC_FILE_PATH: &str = "target/wine/dlls/softpub/softpub.spec";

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

/// Generates the named-export row that `winebuild --def` emits for `export` and `cpu`.
pub fn def_line(export: &Export, cpu: Cpu) -> String {
    let decoration = if cpu.decorates_stdcall() {
        format!("@{}", export.stack_bytes())
    } else {
        String::new()
    };
    let forward = match export.kind {
        ExportKind::Stub => String::new(),
        ExportKind::Forward { module, function } => format!("={module}.{function}"),
    };
    let private = if export.private { " PRIVATE" } else { "" };
    format!(
        "  {}{}{} @{}{}",
        export.name, decoration, forward, export.ordinal, private
    )
}

/// Generates the complete `.def` file from the Rust model for `cpu`.
pub fn def_file(cpu: Cpu) -> String {
    let mut output = format!(
        "; File generated automatically from {SPEC_FILE_PATH}; do not edit!\n\nLIBRARY {}\n\nEXPORTS\n",
        super::MODULE_NAME
    );
    for export in EXPORTS {
        output.push_str(&def_line(&export, cpu));
        output.push('\n');
    }
    output
}
