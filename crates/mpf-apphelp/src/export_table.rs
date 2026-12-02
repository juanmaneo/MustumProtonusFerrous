use crate::STUB_EXPORTS;
use SpecArg::{Long, Ptr, Str, Wstr};

/// `MODULE` from `dlls/apphelp/Makefile.in`.
pub const MODULE_NAME: &str = "apphelp.dll";

/// `EXTRADLLFLAGS = -Wb,--prefer-native` from `dlls/apphelp/Makefile.in`. winebuild sets
/// `IMAGE_DLLCHARACTERISTICS_PREFER_NATIVE` in the built PE header (`tools/winebuild/spec32.c`).
pub const PREFER_NATIVE: bool = true;

/// Argument types that `apphelp.spec` uses for the `@ stdcall` exports of this DLL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    Ptr,
    Long,
    Wstr,
    Str,
}

/// An `@ stdcall` export of `apphelp.spec`, which has a body in `apphelp.c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImplementedExport {
    pub name: &'static str,
    pub args: &'static [SpecArg],
}

/// The 13 `@ stdcall` exports of `apphelp.spec`, in spec order, with the spec's argument types.
pub const IMPLEMENTED_EXPORTS: [ImplementedExport; 13] = [
    ImplementedExport {
        name: "ApphelpCheckInstallShieldPackage",
        args: &[Ptr, Wstr],
    },
    ImplementedExport {
        name: "ApphelpCheckMsiPackage",
        args: &[Ptr, Wstr],
    },
    ImplementedExport {
        name: "ApphelpCheckShellObject",
        args: &[Ptr, Long, Ptr],
    },
    ImplementedExport {
        name: "SdbCloseDatabase",
        args: &[Ptr],
    },
    ImplementedExport {
        name: "SdbCreateDatabase",
        args: &[Wstr, Long],
    },
    ImplementedExport {
        name: "SdbGetAppPatchDir",
        args: &[Long, Ptr, Long],
    },
    ImplementedExport {
        name: "SdbGetFirstChild",
        args: &[Ptr, Long],
    },
    ImplementedExport {
        name: "SdbGetPermLayerKeys",
        args: &[Wstr, Ptr, Ptr, Long],
    },
    ImplementedExport {
        name: "SdbInitDatabase",
        args: &[Long, Wstr],
    },
    ImplementedExport {
        name: "SdbOpenDatabase",
        args: &[Wstr, Long],
    },
    ImplementedExport {
        name: "SdbSetPermLayerKeys",
        args: &[Wstr, Wstr, Long],
    },
    ImplementedExport {
        name: "SetPermLayerState",
        args: &[Wstr, Ptr, Ptr, Long, Long],
    },
    ImplementedExport {
        name: "ShimFlushCache",
        args: &[Ptr, Ptr, Str, Long],
    },
];

/// Total number of exports in `apphelp.spec`.
pub const TOTAL_EXPORTS: usize = IMPLEMENTED_EXPORTS.len() + STUB_EXPORTS.len();

/// What an export name of `apphelp.spec` resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// An `@ stdcall` export with a body in `apphelp.c`.
    Implemented(ImplementedExport),
    /// An `@ stub` export: calling it raises the unimplemented-stub exception.
    Stub,
}

/// Looks an export up by its exact spec name, as `GetProcAddress` does. Returns `None` for names
/// the spec does not export.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    if let Some(export) = IMPLEMENTED_EXPORTS.iter().find(|e| e.name == name) {
        return Some(ExportKind::Implemented(*export));
    }
    STUB_EXPORTS.contains(&name).then_some(ExportKind::Stub)
}
