/// `MODULE = xinputuap.dll` from `dlls/xinputuap/Makefile.in`.
pub const MODULE_NAME: &str = "xinputuap.dll";

/// How `dlls/xinputuap/xinputuap.spec` declares an ordinal export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `<ord> stdcall`
    Stdcall,
    /// `<ord> stdcall -private`
    StdcallPrivate,
    /// `<ord> stub`
    Stub,
}

/// One ordinal entry in `dlls/xinputuap/xinputuap.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportEntry {
    pub ordinal: u16,
    pub kind: ExportKind,
    pub name: &'static str,
}

/// All 8 entries in `dlls/xinputuap/xinputuap.spec`, in spec order.
pub const EXPORTS: [ExportEntry; 8] = [
    ExportEntry {
        ordinal: 1,
        kind: ExportKind::StdcallPrivate,
        name: "DllMain",
    },
    ExportEntry {
        ordinal: 2,
        kind: ExportKind::Stdcall,
        name: "XInputEnable",
    },
    ExportEntry {
        ordinal: 3,
        kind: ExportKind::Stub,
        name: "XInputGetAudioDeviceIds",
    },
    ExportEntry {
        ordinal: 4,
        kind: ExportKind::Stdcall,
        name: "XInputGetBatteryInformation",
    },
    ExportEntry {
        ordinal: 5,
        kind: ExportKind::Stdcall,
        name: "XInputGetCapabilities",
    },
    ExportEntry {
        ordinal: 6,
        kind: ExportKind::Stdcall,
        name: "XInputGetKeystroke",
    },
    ExportEntry {
        ordinal: 7,
        kind: ExportKind::Stdcall,
        name: "XInputGetState",
    },
    ExportEntry {
        ordinal: 8,
        kind: ExportKind::Stdcall,
        name: "XInputSetState",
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
