//! The named exports and stdcall signatures from `dlls/dinput8/dinput8.spec`.

/// How the Wine spec declares an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// Public stdcall export.
    Stdcall,
    /// `stdcall -private`: still exported by name, but marked private in the spec.
    StdcallPrivate,
}

/// One declaration in `dinput8.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    pub kind: ExportKind,
    /// Number of 32-bit stdcall arguments in the spec declaration.
    pub argument_count: u8,
}

/// `dinput8.spec`, in source order. The `@` declarations assign no spec ordinal.
pub static EXPORTS: [Export; 5] = [
    Export {
        name: "DirectInput8Create",
        kind: ExportKind::Stdcall,
        argument_count: 5,
    },
    Export {
        name: "DllCanUnloadNow",
        kind: ExportKind::StdcallPrivate,
        argument_count: 0,
    },
    Export {
        name: "DllGetClassObject",
        kind: ExportKind::StdcallPrivate,
        argument_count: 3,
    },
    Export {
        name: "DllRegisterServer",
        kind: ExportKind::StdcallPrivate,
        argument_count: 0,
    },
    Export {
        name: "DllUnregisterServer",
        kind: ExportKind::StdcallPrivate,
        argument_count: 0,
    },
];

/// Finds a named export. Wine export names are case-sensitive.
pub fn export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
