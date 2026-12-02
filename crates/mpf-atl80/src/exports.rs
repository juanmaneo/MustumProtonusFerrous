use crate::stub::{wine_spec_unimplemented_stub, StubException};

/// Argument types that `dlls/atl80/atl80.spec` uses for `stdcall` exports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgType {
    /// `ptr`.
    Ptr,
    /// `long`.
    Long,
    /// `wstr`, a `const WCHAR *`.
    Wstr,
    /// `str`, a `const char *`.
    Str,
}

/// How `atl80.spec` declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `stdcall` with the listed arguments.
    Stdcall(&'static [ArgType]),
    /// `stub`: winebuild points it at `__wine_spec_unimplemented_stub`.
    Stub,
}

/// One line of `dlls/atl80/atl80.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
}

impl Export {
    /// The number of declared arguments, or `None` for a `stub`, which has no signature.
    pub fn arg_count(&self) -> Option<usize> {
        match self.kind {
            ExportKind::Stdcall(args) => Some(args.len()),
            ExportKind::Stub => None,
        }
    }
}

/// Why a stub lookup failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// The spec has no such name or ordinal.
    NotFound,
    /// The export exists but is `stdcall`, so it raises no stub exception.
    NotAStub,
}

/// The export table of `dlls/atl80/atl80.spec`, in file (ordinal) order.
/// Ordinals 16, 21, 33 and 57 are unassigned.
pub const ATL80_EXPORTS: [Export; 53] = [
    Export {
        ordinal: 10,
        name: "AtlAdvise",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 11,
        name: "AtlUnadvise",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Long]),
    },
    Export {
        ordinal: 12,
        name: "AtlFreeMarshalStream",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 13,
        name: "AtlMarshalPtrInProc",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 14,
        name: "AtlUnmarshalPtr",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 15,
        name: "AtlComModuleGetClassObject",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 17,
        name: "AtlComModuleRegisterClassObjects",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Long, ArgType::Long]),
    },
    Export {
        ordinal: 18,
        name: "AtlComModuleRegisterServer",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Long, ArgType::Ptr]),
    },
    Export {
        ordinal: 19,
        name: "AtlRegisterTypeLib",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Wstr]),
    },
    Export {
        ordinal: 20,
        name: "AtlComModuleRevokeClassObjects",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 22,
        name: "AtlComModuleUnregisterServer",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Long, ArgType::Ptr]),
    },
    Export {
        ordinal: 23,
        name: "AtlUpdateRegistryFromResourceD",
        kind: ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 24,
        name: "AtlWaitWithMessageLoop",
        kind: ExportKind::Stdcall(&[ArgType::Long]),
    },
    Export {
        ordinal: 25,
        name: "AtlSetErrorInfo",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 26,
        name: "AtlCreateTargetDC",
        kind: ExportKind::Stdcall(&[ArgType::Long, ArgType::Ptr]),
    },
    Export {
        ordinal: 27,
        name: "AtlHiMetricToPixel",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 28,
        name: "AtlPixelToHiMetric",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 29,
        name: "AtlDevModeW2A",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 30,
        name: "AtlComPtrAssign",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 31,
        name: "AtlComQIPtrAssign",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 32,
        name: "AtlInternalQueryInterface",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 34,
        name: "AtlGetVersion",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 35,
        name: "AtlAxDialogBoxW",
        kind: ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Long,
        ]),
    },
    Export {
        ordinal: 36,
        name: "AtlAxDialogBoxA",
        kind: ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Str,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Long,
        ]),
    },
    Export {
        ordinal: 37,
        name: "AtlAxCreateDialogW",
        kind: ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Long,
        ]),
    },
    Export {
        ordinal: 38,
        name: "AtlAxCreateDialogA",
        kind: ExportKind::Stdcall(&[
            ArgType::Long,
            ArgType::Str,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Long,
        ]),
    },
    Export {
        ordinal: 39,
        name: "AtlAxCreateControl",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 40,
        name: "AtlAxCreateControlEx",
        kind: ExportKind::Stdcall(&[
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 41,
        name: "AtlAxAttachControl",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 42,
        name: "AtlAxWinInit",
        kind: ExportKind::Stdcall(&[]),
    },
    Export {
        ordinal: 43,
        name: "AtlWinModuleAddCreateWndData",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 44,
        name: "AtlWinModuleExtractCreateWndData",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 45,
        name: "AtlWinModuleRegisterWndClassInfoW",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 46,
        name: "AtlWinModuleRegisterWndClassInfoA",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 47,
        name: "AtlAxGetControl",
        kind: ExportKind::Stdcall(&[ArgType::Long, ArgType::Ptr]),
    },
    Export {
        ordinal: 48,
        name: "AtlAxGetHost",
        kind: ExportKind::Stdcall(&[ArgType::Long, ArgType::Ptr]),
    },
    Export {
        ordinal: 49,
        name: "AtlRegisterClassCategoriesHelper",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Long]),
    },
    Export {
        ordinal: 50,
        name: "AtlIPersistStreamInit_Load",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 51,
        name: "AtlIPersistStreamInit_Save",
        kind: ExportKind::Stdcall(&[
            ArgType::Ptr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 52,
        name: "AtlIPersistPropertyBag_Load",
        kind: ExportKind::Stdcall(&[
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 53,
        name: "AtlIPersistPropertyBag_Save",
        kind: ExportKind::Stdcall(&[
            ArgType::Ptr,
            ArgType::Long,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 54,
        name: "AtlGetObjectSourceInterface",
        kind: ExportKind::Stdcall(&[
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
        ]),
    },
    Export {
        ordinal: 55,
        name: "AtlUnRegisterTypeLib",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 56,
        name: "AtlLoadTypeLib",
        kind: ExportKind::Stdcall(&[ArgType::Long, ArgType::Wstr, ArgType::Ptr, ArgType::Ptr]),
    },
    Export {
        ordinal: 58,
        name: "AtlModuleAddTermFunc",
        kind: ExportKind::Stdcall(&[ArgType::Ptr, ArgType::Ptr, ArgType::Long]),
    },
    Export {
        ordinal: 59,
        name: "AtlAxCreateControlLic",
        kind: ExportKind::Stdcall(&[
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Wstr,
        ]),
    },
    Export {
        ordinal: 60,
        name: "AtlAxCreateControlLicEx",
        kind: ExportKind::Stdcall(&[
            ArgType::Wstr,
            ArgType::Long,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Ptr,
            ArgType::Wstr,
        ]),
    },
    Export {
        ordinal: 61,
        name: "AtlCreateRegistrar",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 62,
        name: "AtlWinModuleRegisterClassExW",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 63,
        name: "AtlWinModuleRegisterClassExA",
        kind: ExportKind::Stub,
    },
    Export {
        ordinal: 64,
        name: "AtlCallTermFunc",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 65,
        name: "AtlWinModuleInit",
        kind: ExportKind::Stdcall(&[ArgType::Ptr]),
    },
    Export {
        ordinal: 66,
        name: "AtlWinModuleTerm",
        kind: ExportKind::Stub,
    },
];

/// Finds an export by ordinal.
pub fn atl80_export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    ATL80_EXPORTS.iter().find(|e| e.ordinal == ordinal)
}

/// Finds an export by name. The match is case sensitive.
pub fn atl80_export_by_name(name: &str) -> Option<&'static Export> {
    ATL80_EXPORTS.iter().find(|e| e.name == name)
}

fn stub_exception(export: Option<&'static Export>) -> Result<StubException, ExportError> {
    let export = export.ok_or(ExportError::NotFound)?;
    match export.kind {
        ExportKind::Stub => Ok(wine_spec_unimplemented_stub(
            crate::module::ATL80_DLL_NAME,
            export.name,
        )),
        ExportKind::Stdcall(_) => Err(ExportError::NotAStub),
    }
}

/// The record raised by calling the `@ stub` export with this name.
pub fn atl80_stub_exception_by_name(name: &str) -> Result<StubException, ExportError> {
    stub_exception(atl80_export_by_name(name))
}

/// The record raised by calling the `@ stub` export with this ordinal.
pub fn atl80_stub_exception_by_ordinal(ordinal: u16) -> Result<StubException, ExportError> {
    stub_exception(atl80_export_by_ordinal(ordinal))
}
