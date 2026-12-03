//! The export table of `dlls/acledit/acledit.spec`, with ordinal dispatch.
//!
//! Ported from the spec file only. `acledit.spec` has eight entries: six `stub`
//! lines, `stdcall FMExtensionProcW(long long long)`, and the private
//! `stdcall -private DllMain(long long ptr)`.

use crate::{export_stub, fm_extension_proc_w, StubException};

/// How an entry is declared in `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecKind {
    /// `stub NAME`.
    Stub,
    /// `stdcall NAME(...)` with `arg_count` 4-byte arguments (`long` or `ptr`).
    Stdcall { arg_count: u8 },
}

/// One line of `acledit.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecEntry {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: SpecKind,
    /// Declared with `-private`: not in the export table.
    pub private: bool,
}

impl SpecEntry {
    /// Size of the stack arguments of a `stdcall` entry on i386, where `long` and
    /// `ptr` are 4 bytes each (winebuild `get_args_size`). `None` for stubs.
    #[must_use]
    pub fn stdcall_arg_bytes(&self) -> Option<u32> {
        match self.kind {
            SpecKind::Stub => None,
            SpecKind::Stdcall { arg_count } => Some(u32::from(arg_count) * 4),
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
        kind: SpecKind::Stdcall { arg_count: 3 },
        private: false,
    },
    SpecEntry {
        ordinal: 5,
        name: "DllMain",
        kind: SpecKind::Stdcall { arg_count: 3 },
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
    /// The entry is `-private` and is not reachable as an export.
    PrivateExport,
}

impl core::fmt::Display for SpecError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownOrdinal(ordinal) => {
                write!(f, "no acledit.spec entry with ordinal {ordinal}")
            }
            Self::UnknownName => f.write_str("no acledit.spec entry with this name"),
            Self::PrivateExport => f.write_str("acledit.spec entry is private"),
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

/// The ordinal of a public export; private entries yield [`SpecError::PrivateExport`].
pub fn export_ordinal(name: &str) -> Result<u16, SpecError> {
    let entry = spec_entry_by_name(name)?;
    if entry.private {
        return Err(SpecError::PrivateExport);
    }
    Ok(entry.ordinal)
}

/// Result of calling a public export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportCall {
    /// The export returned this `LONG`.
    Returned(i32),
    /// The export is a `stub` and raised the Wine stub exception.
    Raised(StubException<'static>),
}

/// Calls a public export by ordinal with `FMExtensionProcW`-shaped arguments.
///
/// Ordinal 4 runs [`fm_extension_proc_w`]; `stub` ordinals yield the exception the
/// stub raises. Private entries and unknown ordinals are errors.
pub fn call_export_by_ordinal(
    ordinal: u16,
    hwnd: usize,
    event: usize,
    lparam: isize,
) -> Result<ExportCall, SpecError> {
    let entry = spec_entry_by_ordinal(ordinal)?;
    if entry.private {
        return Err(SpecError::PrivateExport);
    }
    Ok(match entry.kind {
        SpecKind::Stub => ExportCall::Raised(export_stub(entry.name)),
        SpecKind::Stdcall { .. } => ExportCall::Returned(fm_extension_proc_w(hwnd, event, lparam)),
    })
}
