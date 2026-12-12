/// How `dlls/mgmtapi/mgmtapi.spec` exports a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// `@ stdcall`: a real function, ported as [`crate::snmp_mgr_open`] or [`crate::snmp_mgr_trap_listen`].
    Stdcall,
    /// `@ stub`: raises `EXCEPTION_WINE_STUB` through [`crate::wine_spec_unimplemented_stub`].
    Stub,
}

/// Argument types in a Wine spec signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportArg {
    /// `str`, passed as a pointer.
    Str,
    /// `long`, a 32-bit integer.
    Long,
    /// `ptr`, a pointer.
    Ptr,
}

/// One `mgmtapi.spec` entry, in spec order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub args: &'static [ExportArg],
}

impl Export {
    /// Whether winebuild includes this entry in ordinary import libraries.
    ///
    /// Wine 11.22 marks `@ stub` exports `PRIVATE` in generated `.def` files.
    #[must_use]
    pub fn importable(self) -> bool {
        matches!(self.kind, ExportKind::Stdcall)
    }

    /// Stack-argument byte count on i386. Stub exports have no spec signature.
    #[must_use]
    pub fn stdcall_arg_bytes(self) -> Option<u32> {
        if !matches!(self.kind, ExportKind::Stdcall) {
            return None;
        }
        Some(self.args.len() as u32 * 4)
    }
}

/// The `mgmtapi.spec` export table, including winebuild's assigned ordinals.
pub const EXPORTS: [Export; 9] = [
    Export {
        ordinal: 1,
        name: "SnmpMgrClose",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 2,
        name: "SnmpMgrCtl",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 3,
        name: "SnmpMgrGetTrap",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 4,
        name: "SnmpMgrGetTrapEx",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 5,
        name: "SnmpMgrOidToStr",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 6,
        name: "SnmpMgrOpen",
        kind: ExportKind::Stdcall,
        args: &[
            ExportArg::Str,
            ExportArg::Str,
            ExportArg::Long,
            ExportArg::Long,
        ],
    },
    Export {
        ordinal: 7,
        name: "SnmpMgrRequest",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 8,
        name: "SnmpMgrStrToOid",
        kind: ExportKind::Stub,
        args: &[],
    },
    Export {
        ordinal: 9,
        name: "SnmpMgrTrapListen",
        kind: ExportKind::Stdcall,
        args: &[ExportArg::Ptr],
    },
];

fn export(name: &str) -> Option<Export> {
    EXPORTS.iter().copied().find(|entry| entry.name == name)
}

/// The kind of `name`, or `None` when the spec does not export it. Names are case-sensitive.
pub fn export_kind(name: &str) -> Option<ExportKind> {
    export(name).map(|entry| entry.kind)
}

/// The PE export ordinal of `name`, or `None` when the spec does not export it.
pub fn export_ordinal(name: &str) -> Option<u16> {
    export(name).map(|entry| entry.ordinal)
}

/// The ordinal of an entry available through an ordinary Wine import library.
pub fn import_ordinal(name: &str) -> Option<u16> {
    export(name)
        .filter(|entry| entry.importable())
        .map(|entry| entry.ordinal)
}
