/// How Wine declares one export in `prntvpt.spec`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    /// A `stdcall` export with a Wine implementation or a loader-managed entry point.
    Stdcall,
    /// A `stdcall -private` export.
    PrivateStdcall,
    /// A Wine `@ stub` export; calling it raises the standard unimplemented-stub exception.
    Stub,
    /// An export forwarded to another `prntvpt` export.
    Alias(&'static str),
}

/// Metadata for one export in Wine's `prntvpt.spec`, in spec order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Export {
    /// Export's exact case-sensitive name.
    pub name: &'static str,
    /// Declaration or forward kind.
    pub kind: ExportKind,
}

/// The complete 27-entry export table from `dlls/prntvpt/prntvpt.spec`.
pub const EXPORTS: [Export; 27] = [
    Export {
        name: "PTQuerySchemaVersionSupport",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTOpenProvider",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTOpenProviderEx",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTCloseProvider",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "BindPTProviderThunk",
        kind: ExportKind::Alias("PTOpenProviderEx"),
    },
    Export {
        name: "PTGetPrintCapabilities",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTMergeAndValidatePrintTicket",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTConvertPrintTicketToDevMode",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTConvertDevModeToPrintTicket",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "PTReleaseMemory",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "ConvertDevModeToPrintTicketThunk2",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "ConvertDevModeToPrintTicketThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "ConvertPrintTicketToDevModeThunk2",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "ConvertPrintTicketToDevModeThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "DllCanUnloadNow",
        kind: ExportKind::PrivateStdcall,
    },
    Export {
        name: "DllGetClassObject",
        kind: ExportKind::Stub,
    },
    Export {
        name: "DllMain",
        kind: ExportKind::PrivateStdcall,
    },
    Export {
        name: "DllRegisterServer",
        kind: ExportKind::PrivateStdcall,
    },
    Export {
        name: "DllUnregisterServer",
        kind: ExportKind::PrivateStdcall,
    },
    Export {
        name: "GetDeviceDefaultPrintTicketThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "GetDeviceNamespacesThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "GetPrintCapabilitiesThunk2",
        kind: ExportKind::Stdcall,
    },
    Export {
        name: "GetPrintCapabilitiesThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "GetSchemaVersionThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "MergeAndValidatePrintTicketThunk2",
        kind: ExportKind::Stub,
    },
    Export {
        name: "MergeAndValidatePrintTicketThunk",
        kind: ExportKind::Stub,
    },
    Export {
        name: "UnbindPTProviderThunk",
        kind: ExportKind::Alias("PTCloseProvider"),
    },
];

/// Looks up an export by its exact, case-sensitive name.
pub fn export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

/// Returns the export kind for a name, if it appears in `prntvpt.spec`.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export(name).map(|entry| entry.kind)
}

/// Resolves an export name through any aliases to its final declaration.
///
/// Returns `None` for unknown targets and for alias cycles.
pub fn resolve_export(name: &str) -> Option<&'static Export> {
    let mut current = export(name)?;

    // The table is finite, so a valid alias chain cannot require more steps than
    // there are entries. This also bounds malformed chains containing a cycle.
    for _ in 0..EXPORTS.len() {
        match current.kind {
            ExportKind::Alias(target) => current = export(target)?,
            ExportKind::Stdcall | ExportKind::PrivateStdcall | ExportKind::Stub => {
                return Some(current);
            }
        }
    }

    None
}

/// The Wine exception code used by `__wine_spec_unimplemented_stub`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// The Wine stub exception's noncontinuable flag.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x0000_0001;

/// The portable data returned instead of raising a Wine unimplemented-stub exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StubException {
    /// Exception code.
    pub code: u32,
    /// Exception flags.
    pub flags: u32,
    /// Number of exception parameters.
    pub number_parameters: u32,
    /// Module name passed by Wine's generated stub.
    pub module: &'static str,
    /// Export name passed by Wine's generated stub.
    pub function: &'static str,
}

/// Builds the Wine stub exception record for a declared stub export.
///
/// # Errors
/// Returns [`crate::PrntvptError::UnknownExport`] when `name` is absent from the export table,
/// or [`crate::PrntvptError::InvalidArgument`] when it names a non-stub export.
pub fn wine_stub_exception(name: &str) -> Result<StubException, crate::PrntvptError> {
    let entry = export(name).ok_or_else(|| crate::PrntvptError::UnknownExport(name.to_owned()))?;
    if entry.kind != ExportKind::Stub {
        return Err(crate::PrntvptError::InvalidArgument);
    }
    Ok(StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module: "prntvpt.dll",
        function: entry.name,
    })
}
