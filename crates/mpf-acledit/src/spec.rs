//! The export table of `dlls/acledit/acledit.spec`, with ordinal dispatch.
//!
//! Ported from the spec file only. `acledit.spec` has eight entries: six `stub`
//! lines, `stdcall FMExtensionProcW(long long long)`, and the private
//! `stdcall -private DllMain(long long ptr)`.

use crate::{export_stub, fm_extension_proc_w, StubException};

/// Argument types supported by the signatures in `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    /// A Wine spec `long` argument.
    Long,
    /// A Wine spec `ptr` argument.
    Ptr,
}

/// How an entry is declared in `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecKind {
    /// `stub NAME`.
    Stub,
    /// `stdcall NAME(...)` with the argument types declared in the spec.
    Stdcall { args: &'static [SpecArg] },
}

/// One line of `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecEntry {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: SpecKind,
    /// Declared with `-private`: PE-exported, but not importable by other DLLs.
    pub private: bool,
}

impl SpecEntry {
    /// Size of the stack arguments of a `stdcall` entry on i386, where `long` and
    /// `ptr` are 4 bytes each (winebuild `get_args_size`). `None` for stubs.
    #[must_use]
    pub fn stdcall_arg_bytes(&self) -> Option<u32> {
        match self.kind {
            SpecKind::Stub => None,
            SpecKind::Stdcall { args } => Some(args.len() as u32 * 4),
        }
    }
}

/// Every entry of `acledit.spec`, in ordinal order.
pub const SPEC_ENTRIES: [SpecEntry; 8] = [
    SpecEntry {
        ordinal: 1,
        name: "EditAuditInfo",
        kind: SpecKind::Stub,
        private: false,
    },
    SpecEntry {
        ordinal: 2,
        name: "EditOwnerInfo",
        kind: SpecKind::Stub,
        private: false,
    },
    SpecEntry {
        ordinal: 3,
        name: "EditPermissionInfo",
        kind: SpecKind::Stub,
        private: false,
    },
    SpecEntry {
        ordinal: 4,
        name: "FMExtensionProcW",
        kind: SpecKind::Stdcall {
            args: &[SpecArg::Long, SpecArg::Long, SpecArg::Long],
        },
        private: false,
    },
    SpecEntry {
        ordinal: 5,
        name: "DllMain",
        kind: SpecKind::Stdcall {
            args: &[SpecArg::Long, SpecArg::Long, SpecArg::Ptr],
        },
        private: true,
    },
    SpecEntry {
        ordinal: 6,
        name: "SedDiscretionaryAclEditor",
        kind: SpecKind::Stub,
        private: false,
    },
    SpecEntry {
        ordinal: 7,
        name: "SedSystemAclEditor",
        kind: SpecKind::Stub,
        private: false,
    },
    SpecEntry {
        ordinal: 8,
        name: "SedTakeOwnership",
        kind: SpecKind::Stub,
        private: false,
    },
];

/// Errors from spec-table lookups and dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecError {
    /// No entry has this ordinal.
    UnknownOrdinal(u16),
    /// No entry has this name (names are case-sensitive).
    UnknownName,
    /// The entry is `-private` and cannot be imported by another DLL.
    PrivateImport,
}

impl core::fmt::Display for SpecError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownOrdinal(ordinal) => {
                write!(f, "no acledit.spec entry with ordinal {ordinal}")
            }
            Self::UnknownName => f.write_str("no acledit.spec entry with this name"),
            Self::PrivateImport => {
                f.write_str("acledit.spec entry is private and cannot be imported")
            }
        }
    }
}

impl std::error::Error for SpecError {}

/// Looks up a spec entry by ordinal, private entries included.
pub fn spec_entry_by_ordinal(ordinal: u16) -> Result<SpecEntry, SpecError> {
    SPEC_ENTRIES
        .iter()
        .copied()
        .find(|entry| entry.ordinal == ordinal)
        .ok_or(SpecError::UnknownOrdinal(ordinal))
}

/// Looks up a spec entry by exact name, private entries included.
pub fn spec_entry_by_name(name: &str) -> Result<SpecEntry, SpecError> {
    SPEC_ENTRIES
        .iter()
        .copied()
        .find(|entry| entry.name == name)
        .ok_or(SpecError::UnknownName)
}

/// The ordinal of a PE export, including entries marked `-private`.
pub fn export_ordinal(name: &str) -> Result<u16, SpecError> {
    Ok(spec_entry_by_name(name)?.ordinal)
}

/// The ordinal of an entry importable by another DLL.
///
/// Wine's `-private` flag does not remove an entry from the PE export table; it
/// only prevents ordinary import-library linking. Private entries remain
/// accessible by name or ordinal through `GetProcAddress`.
pub fn import_ordinal(name: &str) -> Result<u16, SpecError> {
    let entry = spec_entry_by_name(name)?;
    if entry.private {
        return Err(SpecError::PrivateImport);
    }
    Ok(entry.ordinal)
}

/// Result of calling a PE export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportCall {
    /// `FMExtensionProcW` returned this `LONG`.
    Returned(i32),
    /// The private `DllMain` export returned this modeled outcome.
    DllMain(crate::DllMainOutcome),
    /// The export is a `stub` and raised the Wine stub exception.
    Raised(StubException<'static>),
}

/// Calls a PE export by ordinal.
///
/// For ordinal 4, `first`, `second`, and `third` are the arguments to
/// [`fm_extension_proc_w`]. For ordinal 5, `second` is the `DWORD reason` passed
/// to the private default `DllMain`; `first` and `third` are ignored. Private
/// entries are callable through the export table, though they cannot be linked
/// through an ordinary Wine import library.
pub fn call_export_by_ordinal(
    ordinal: u16,
    first: usize,
    second: usize,
    third: isize,
) -> Result<ExportCall, SpecError> {
    let entry = spec_entry_by_ordinal(ordinal)?;
    Ok(match entry.kind {
        SpecKind::Stub => ExportCall::Raised(export_stub(entry.name)),
        SpecKind::Stdcall { .. } if entry.name == "FMExtensionProcW" => {
            ExportCall::Returned(fm_extension_proc_w(first, second, third))
        }
        SpecKind::Stdcall { .. } if entry.name == "DllMain" => {
            ExportCall::DllMain(crate::dll_main(second as u32))
        }
        SpecKind::Stdcall { .. } => unreachable!("unmodeled acledit stdcall export"),
    })
}
