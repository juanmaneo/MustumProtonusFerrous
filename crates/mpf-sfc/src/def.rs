use crate::{Export, EXPORTS};

/// `MODULE` from `dlls/sfc/Makefile.in`, written as `LIBRARY` in winebuild's `.def` output.
pub const MODULE_NAME: &str = "sfc.dll";

/// `IMPORTLIB` from `dlls/sfc/Makefile.in`.
pub const IMPORT_LIB: &str = "sfc";

/// `EXTRADLLFLAGS` from `dlls/sfc/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wl,-noentry"];

/// The source list from `dlls/sfc/Makefile.in`.
pub const SOURCES: [&str; 1] = ["sfc.spec"];

const SPEC_FILE_NAME: &str = "target/wine/dlls/sfc/sfc.spec";

/// The targets `winebuild` builds `sfc.spec` for, named by their `-b` CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    I386,
    X86_64,
    Arm,
    Arm64,
}

impl Cpu {
    fn decorates_stdcall(self) -> bool {
        self == Cpu::I386
    }
}

/// The `EXPORTS` line that `winebuild --def` writes for a named export on `cpu`.
pub fn def_line(export: &Export, cpu: Cpu) -> Option<String> {
    let name = export.name?;
    let decoration = if cpu.decorates_stdcall() {
        format!("@{}", export.stack_bytes())
    } else {
        String::new()
    };
    Some(format!(
        "  {name}{decoration}={} @{}",
        export.link_name, export.ordinal
    ))
}

/// The whole `.def` file that `winebuild --def -E target/wine/dlls/sfc/sfc.spec` writes for `cpu`.
pub fn def_file(cpu: Cpu) -> String {
    let mut out = format!(
        "; File generated automatically from {SPEC_FILE_NAME}; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        if let Some(line) = def_line(&export, cpu) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}
