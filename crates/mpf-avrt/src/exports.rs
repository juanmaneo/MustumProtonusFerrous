//! Export declarations from Wine's `dlls/avrt/avrt.spec`.

/// How an AVRT export is declared in `avrt.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// An `@ stdcall` function implemented by `main.c`.
    Stdcall,
    /// An `@ stub` which raises Wine's unimplemented-export exception.
    Stub,
}

/// Argument types used in AVRT's stdcall declarations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    Long,
    Ptr,
    Str,
    Wstr,
}

impl SpecArg {
    /// Bytes occupied on the i386 stdcall stack.
    pub const fn stack_bytes_i386(self) -> u32 {
        match self {
            SpecArg::Long | SpecArg::Ptr | SpecArg::Str | SpecArg::Wstr => 4,
        }
    }
}

/// One export from `avrt.spec`, with its implicit ordinal and import visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub args: &'static [SpecArg],
    /// `true` when winebuild emits `PRIVATE` for this export.
    pub private: bool,
}

const fn stdcall(ordinal: u16, name: &'static str, args: &'static [SpecArg]) -> Export {
    Export {
        ordinal,
        name,
        kind: ExportKind::Stdcall,
        args,
        private: false,
    }
}

const fn stub(ordinal: u16, name: &'static str) -> Export {
    Export {
        ordinal,
        name,
        kind: ExportKind::Stub,
        args: &[],
        private: true,
    }
}

/// All fourteen exports from Wine 11.22's `avrt.spec`, in spec order.
pub const EXPORTS: &[Export] = &[
    stdcall(
        1,
        "AvQuerySystemResponsiveness",
        &[SpecArg::Long, SpecArg::Ptr],
    ),
    stdcall(2, "AvRevertMmThreadCharacteristics", &[SpecArg::Long]),
    stub(3, "AvRtCreateThreadOrderingGroup"),
    stub(4, "AvRtCreateThreadOrderingGroupExA"),
    stub(5, "AvRtCreateThreadOrderingGroupExW"),
    stub(6, "AvRtDeleteThreadOrderingGroup"),
    stub(7, "AvRtJoinThreadOrderingGroup"),
    stub(8, "AvRtLeaveThreadOrderingGroup"),
    stub(9, "AvRtWaitOnThreadOrderingGroup"),
    stdcall(
        10,
        "AvSetMmMaxThreadCharacteristicsA",
        &[SpecArg::Str, SpecArg::Str, SpecArg::Ptr],
    ),
    stdcall(
        11,
        "AvSetMmMaxThreadCharacteristicsW",
        &[SpecArg::Wstr, SpecArg::Wstr, SpecArg::Ptr],
    ),
    stdcall(
        12,
        "AvSetMmThreadCharacteristicsA",
        &[SpecArg::Str, SpecArg::Ptr],
    ),
    stdcall(
        13,
        "AvSetMmThreadCharacteristicsW",
        &[SpecArg::Wstr, SpecArg::Ptr],
    ),
    stdcall(14, "AvSetMmThreadPriority", &[SpecArg::Ptr, SpecArg::Long]),
];

/// Looks up an export by its exact, case-sensitive name.
pub fn export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

/// Looks up an export by its PE ordinal.
pub fn export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}

/// The ordinal for an exported name, or `None` for an unknown name.
pub fn export_ordinal(name: &str) -> Option<u16> {
    export(name).map(|entry| entry.ordinal)
}

/// The ordinal available through an ordinary Wine import library.
pub fn import_ordinal(name: &str) -> Option<u16> {
    export(name)
        .filter(|entry| !entry.private)
        .map(|entry| entry.ordinal)
}
