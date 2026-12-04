pub const MODULE_NAME: &str = "xactengine2_4.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallingConvention {
    Stdcall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    Ptr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub name: &'static str,
    pub ordinal: u16,
    pub calling_convention: CallingConvention,
    pub arguments: &'static [SpecArg],
    pub private: bool,
    pub forwarder: Option<&'static str>,
}

const NO_ARGS: &[SpecArg] = &[];
const THREE_POINTER_ARGS: &[SpecArg] = &[SpecArg::Ptr, SpecArg::Ptr, SpecArg::Ptr];

/// The PE exports declared in `dlls/xactengine2_4/xactengine2_4.spec`, in ordinal order.
///
/// Wine assigns ordinals starting at 1 to the four `@` entries in declaration order.
pub const EXPORTS: [ExportEntry; 4] = [
    ExportEntry {
        name: "DllCanUnloadNow",
        ordinal: 1,
        calling_convention: CallingConvention::Stdcall,
        arguments: NO_ARGS,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllGetClassObject",
        ordinal: 2,
        calling_convention: CallingConvention::Stdcall,
        arguments: THREE_POINTER_ARGS,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllRegisterServer",
        ordinal: 3,
        calling_convention: CallingConvention::Stdcall,
        arguments: NO_ARGS,
        private: true,
        forwarder: None,
    },
    ExportEntry {
        name: "DllUnregisterServer",
        ordinal: 4,
        calling_convention: CallingConvention::Stdcall,
        arguments: NO_ARGS,
        private: true,
        forwarder: None,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

pub fn find_by_ordinal(ordinal: u16) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
