use crate::dlldata::{GET_PROXY_DLL_INFO_ORDINAL, PS_FACTORY_BUFFER_CLSID};

/// `MODULE` in `dlls/actxprxy/Makefile.in`.
pub const MODULE_NAME: &str = "actxprxy.dll";

/// `IMPORTS` in `dlls/actxprxy/Makefile.in`.
pub const IMPORTS: [&str; 4] = ["uuid", "oleaut32", "ole32", "rpcrt4"];

/// `dlldata_EXTRADEFS` in `dlls/actxprxy/Makefile.in`.
pub const EXTRA_DEFS: [&str; 2] = ["-DWINE_REGISTER_DLL", "-DPROXY_DELEGATION"];

/// `SOURCES` in `dlls/actxprxy/Makefile.in`, in file order.
pub const SOURCES: [&str; 13] = [
    "actxprxy_activscp.idl",
    "actxprxy_comcat.idl",
    "actxprxy_docobj.idl",
    "actxprxy_hlink.idl",
    "actxprxy_htiface.idl",
    "actxprxy_htiframe.idl",
    "actxprxy_objsafe.idl",
    "actxprxy_ocmm.idl",
    "actxprxy_servprov.idl",
    "actxprxy_shldisp.idl",
    "actxprxy_shobjidl.idl",
    "actxprxy_urlhist.idl",
    "usrmarshal.c",
];

/// Calling convention keyword of an `actxprxy.spec` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallingConvention {
    Stdcall,
}

/// Argument type keyword in an `actxprxy.spec` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    Ptr,
}

/// One line of `actxprxy.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    /// The explicit ordinal, or `None` for an `@` line (ordinal left to winebuild).
    pub ordinal: Option<u16>,
    pub name: &'static str,
    pub convention: CallingConvention,
    /// The `-private` flag.
    pub private: bool,
    /// Whether the line is an `@ stub` entry.
    pub is_stub: bool,
    pub args: &'static [SpecArg],
}

/// All exports of `actxprxy.spec`, in file order.
pub const EXPORTS: &[ExportEntry] = &[
    ExportEntry {
        ordinal: Some(GET_PROXY_DLL_INFO_ORDINAL),
        name: "GetProxyDllInfo",
        convention: CallingConvention::Stdcall,
        private: true,
        is_stub: false,
        args: &[SpecArg::Ptr, SpecArg::Ptr],
    },
    ExportEntry {
        ordinal: None,
        name: "DllCanUnloadNow",
        convention: CallingConvention::Stdcall,
        private: true,
        is_stub: false,
        args: &[],
    },
    ExportEntry {
        ordinal: None,
        name: "DllGetClassObject",
        convention: CallingConvention::Stdcall,
        private: true,
        is_stub: false,
        args: &[SpecArg::Ptr, SpecArg::Ptr, SpecArg::Ptr],
    },
    ExportEntry {
        ordinal: None,
        name: "DllRegisterServer",
        convention: CallingConvention::Stdcall,
        private: true,
        is_stub: false,
        args: &[],
    },
    ExportEntry {
        ordinal: None,
        name: "DllUnregisterServer",
        convention: CallingConvention::Stdcall,
        private: true,
        is_stub: false,
        args: &[],
    },
];

/// One `actxprxy_*.idl` wrapper: it includes `included_idl` and declares the `PSFactoryBuffer`
/// coclass with `threading(both)` and the shared uuid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrapperIdl {
    pub file: &'static str,
    pub included_idl: &'static str,
    pub class_id: u128,
    pub threading_both: bool,
}

/// The twelve IDL wrappers, in `Makefile.in` order.
pub const WRAPPER_IDLS: &[WrapperIdl] = &[
    WrapperIdl {
        file: "actxprxy_activscp.idl",
        included_idl: "activscp.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_comcat.idl",
        included_idl: "comcat.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_docobj.idl",
        included_idl: "docobj.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_hlink.idl",
        included_idl: "hlink.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_htiface.idl",
        included_idl: "htiface.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_htiframe.idl",
        included_idl: "htiframe.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_objsafe.idl",
        included_idl: "objsafe.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_ocmm.idl",
        included_idl: "ocmm.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_servprov.idl",
        included_idl: "servprov.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_shldisp.idl",
        included_idl: "shldisp.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_shobjidl.idl",
        included_idl: "shobjidl.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
    WrapperIdl {
        file: "actxprxy_urlhist.idl",
        included_idl: "urlhist.idl",
        class_id: PS_FACTORY_BUFFER_CLSID,
        threading_both: true,
    },
];

/// Lookup failures for the manifest tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    UnknownExport(String),
    UnknownIdl(String),
}

impl core::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownExport(name) => write!(f, "actxprxy.spec has no export named {name}"),
            Self::UnknownIdl(name) => write!(f, "no actxprxy wrapper includes {name}"),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Finds an `actxprxy.spec` export by its exact name.
pub fn export_by_name(name: &str) -> Result<&'static ExportEntry, ManifestError> {
    EXPORTS
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| ManifestError::UnknownExport(name.to_string()))
}

/// Finds the wrapper that includes the given base IDL file.
pub fn wrapper_for_idl(included_idl: &str) -> Result<&'static WrapperIdl, ManifestError> {
    WRAPPER_IDLS
        .iter()
        .find(|w| w.included_idl == included_idl)
        .ok_or_else(|| ManifestError::UnknownIdl(included_idl.to_string()))
}
