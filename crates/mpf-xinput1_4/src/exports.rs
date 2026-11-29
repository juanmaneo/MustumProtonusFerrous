/// `MODULE = xinput1_4.dll` from `dlls/xinput1_4/Makefile.in`.
pub const MODULE_NAME: &str = "xinput1_4.dll";

/// How `dlls/xinput1_4/xinput1_4.spec` declares an ordinal export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `<ord> stdcall`
    Stdcall,
    /// `<ord> stdcall -private`
    StdcallPrivate,
    /// `<ord> stub`
    Stub,
}

/// One ordinal entry in `dlls/xinput1_4/xinput1_4.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub ordinal: u16,
    pub kind: ExportKind,
    pub name: &'static str,
}

/// All 10 entries in `dlls/xinput1_4/xinput1_4.spec`, in spec order.
pub const EXPORTS: [ExportEntry; 10] = [
    ExportEntry {
        ordinal: 1,
        kind: ExportKind::StdcallPrivate,
        name: "DllMain",
    },
    ExportEntry {
        ordinal: 2,
        kind: ExportKind::Stdcall,
        name: "XInputGetState",
    },
    ExportEntry {
        ordinal: 3,
        kind: ExportKind::Stdcall,
        name: "XInputSetState",
    },
    ExportEntry {
        ordinal: 4,
        kind: ExportKind::Stdcall,
        name: "XInputGetCapabilities",
    },
    ExportEntry {
        ordinal: 5,
        kind: ExportKind::Stdcall,
        name: "XInputEnable",
    },
    ExportEntry {
        ordinal: 7,
        kind: ExportKind::Stdcall,
        name: "XInputGetBatteryInformation",
    },
    ExportEntry {
        ordinal: 8,
        kind: ExportKind::Stdcall,
        name: "XInputGetKeystroke",
    },
    ExportEntry {
        ordinal: 10,
        kind: ExportKind::Stub,
        name: "XInputGetAudioDeviceIds",
    },
    ExportEntry {
        ordinal: 100,
        kind: ExportKind::Stdcall,
        name: "XInputGetStateEx",
    },
    ExportEntry {
        ordinal: 108,
        kind: ExportKind::Stdcall,
        name: "XInputGetCapabilitiesEx",
    },
];

/// Looks up an export entry by exact case-sensitive name.
pub fn find_by_name(name: &str) -> Option<ExportEntry> {
    EXPORTS.iter().copied().find(|entry| entry.name == name)
}

/// Looks up an export entry by ordinal number.
pub fn find_by_ordinal(ordinal: u16) -> Option<ExportEntry> {
    EXPORTS
        .iter()
        .copied()
        .find(|entry| entry.ordinal == ordinal)
}
