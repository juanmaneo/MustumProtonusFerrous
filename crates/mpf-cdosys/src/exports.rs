/// Calling convention declared for a DLL export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallingConvention {
    /// 32-bit Windows stdcall convention.
    Stdcall,
}

/// Metadata for one exported DLL function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DllExport {
    /// Export name as declared in the module definition file.
    pub name: &'static str,
    /// Calling convention declared for the export.
    pub calling_convention: CallingConvention,
    /// Number of arguments in the export declaration.
    pub argument_count: usize,
    /// Whether the export is marked private in the module definition file.
    pub private: bool,
}

/// Export metadata declared in Wine's `dlls/cdosys/cdosys.spec`.
pub const CDOSYS_EXPORTS: [DllExport; 4] = [
    DllExport {
        name: "DllCanUnloadNow",
        calling_convention: CallingConvention::Stdcall,
        argument_count: 0,
        private: true,
    },
    DllExport {
        name: "DllGetClassObject",
        calling_convention: CallingConvention::Stdcall,
        argument_count: 3,
        private: true,
    },
    DllExport {
        name: "DllRegisterServer",
        calling_convention: CallingConvention::Stdcall,
        argument_count: 0,
        private: true,
    },
    DllExport {
        name: "DllUnregisterServer",
        calling_convention: CallingConvention::Stdcall,
        argument_count: 0,
        private: true,
    },
];
