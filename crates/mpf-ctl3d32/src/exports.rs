/// How `dlls/ctl3d32/ctl3d32.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// A `stdcall` function with an implementation in `ctl3d32.c`.
    Stdcall,
    /// A spec stub that raises `EXCEPTION_WINE_STUB` when called.
    Stub,
}

/// One named entry from `dlls/ctl3d32/ctl3d32.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// The ordinal at the start of the spec line.
    pub ordinal: u16,
    /// The exported name, case-sensitive.
    pub name: &'static str,
    /// The calling convention or stub behavior specified for this entry.
    pub kind: ExportKind,
    /// Number of 32-bit arguments declared by the spec.
    pub argument_count: u8,
}

/// The `ctl3d32.spec` export table in spec order. Ordinals 14 and 15 are not exported.
pub const EXPORTS: [Export; 25] = [
    Export {
        ordinal: 1,
        name: "Ctl3dGetVer",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 2,
        name: "Ctl3dSubclassDlg",
        kind: ExportKind::Stdcall,
        argument_count: 2,
    },
    Export {
        ordinal: 3,
        name: "Ctl3dSubclassCtl",
        kind: ExportKind::Stdcall,
        argument_count: 1,
    },
    Export {
        ordinal: 4,
        name: "Ctl3dCtlColor",
        kind: ExportKind::Stdcall,
        argument_count: 2,
    },
    Export {
        ordinal: 5,
        name: "Ctl3dEnabled",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 6,
        name: "Ctl3dColorChange",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 7,
        name: "BtnWndProc3d",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 8,
        name: "EditWndProc3d",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 9,
        name: "ListWndProc3d",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 10,
        name: "ComboWndProc3d",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 11,
        name: "StaticWndProc3d",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 12,
        name: "Ctl3dRegister",
        kind: ExportKind::Stdcall,
        argument_count: 1,
    },
    Export {
        ordinal: 13,
        name: "Ctl3dUnregister",
        kind: ExportKind::Stdcall,
        argument_count: 1,
    },
    Export {
        ordinal: 16,
        name: "Ctl3dAutoSubclass",
        kind: ExportKind::Stdcall,
        argument_count: 1,
    },
    Export {
        ordinal: 17,
        name: "Ctl3dDlgProc",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 18,
        name: "Ctl3dCtlColorEx",
        kind: ExportKind::Stdcall,
        argument_count: 3,
    },
    Export {
        ordinal: 19,
        name: "Ctl3dSetStyle",
        kind: ExportKind::Stub,
        argument_count: 0,
    },
    Export {
        ordinal: 20,
        name: "Ctl3dDlgFramePaint",
        kind: ExportKind::Stdcall,
        argument_count: 4,
    },
    Export {
        ordinal: 21,
        name: "Ctl3dSubclassDlgEx",
        kind: ExportKind::Stdcall,
        argument_count: 2,
    },
    Export {
        ordinal: 22,
        name: "Ctl3dWinIniChange",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 23,
        name: "Ctl3dIsAutoSubclass",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 24,
        name: "Ctl3dUnAutoSubclass",
        kind: ExportKind::Stdcall,
        argument_count: 0,
    },
    Export {
        ordinal: 25,
        name: "Ctl3dSubclassCtlEx",
        kind: ExportKind::Stdcall,
        argument_count: 2,
    },
    Export {
        ordinal: 26,
        name: "Ctl3dUnsubclassCtl",
        kind: ExportKind::Stdcall,
        argument_count: 1,
    },
    Export {
        ordinal: 27,
        name: "Ctl3dAutoSubclassEx",
        kind: ExportKind::Stdcall,
        argument_count: 2,
    },
];

/// Looks up a spec export by its case-sensitive name.
pub fn export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
