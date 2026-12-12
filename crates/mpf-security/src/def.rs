use crate::{Export, EXPORTS};

/// `MODULE` from `dlls/security/Makefile.in`, written as `LIBRARY` in winebuild's `.def` output.
pub const MODULE_NAME: &str = "security.dll";

/// `IMPORTS` from `dlls/security/Makefile.in`.
pub const IMPORTS_DLL: &str = "secur32";

/// `EXTRADLLFLAGS` from `dlls/security/Makefile.in`.
pub const EXTRA_DLL_FLAGS: [&str; 1] = ["-Wl,-noentry"];

/// The source list from `dlls/security/Makefile.in`.
pub const SOURCES: [&str; 1] = ["security.spec"];

const SPEC_FILE_NAME: &str = "target/wine/dlls/security/security.spec";

/// The targets `winebuild` builds `security.spec` for, named by their `-b` CPU.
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

/// The `EXPORTS` line that `winebuild --def` writes for `export` on `cpu`.
pub fn def_line(export: &Export, cpu: Cpu) -> String {
    let decoration = if cpu.decorates_stdcall() {
        format!("@{}", u16::from(export.nb_args) * 4)
    } else {
        String::new()
    };
    format!(
        "  {}{}={} @{}",
        export.name, decoration, export.forward, export.ordinal
    )
}

/// The whole `.def` file that `winebuild --def -E target/wine/dlls/security/security.spec` writes.
pub fn def_file(cpu: Cpu) -> String {
    let mut out = format!(
        "; File generated automatically from {SPEC_FILE_NAME}; do not edit!\n\nLIBRARY {MODULE_NAME}\n\nEXPORTS\n"
    );
    for export in EXPORTS {
        out.push_str(&def_line(&export, cpu));
        out.push('\n');
    }
    out
}
