//! Export declarations and name/ordinal dispatch for Wine's `authz.spec`.

use std::fmt;

use crate::stub::{authz_spec_unimplemented_stub, StubException, AUTHZ_SPEC_STUB_EXPORTS};
use crate::stubs::ERROR_CALL_NOT_IMPLEMENTED;
use SpecArg::{Int64, Long, Ptr, Wstr};

/// Argument types used by the `@ stdcall` lines of `authz.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecArg {
    /// `long`
    Long,
    /// `ptr`
    Ptr,
    /// `wstr`
    Wstr,
    /// `int64`
    Int64,
}

impl SpecArg {
    /// Bytes the argument occupies on the i386 stdcall stack.
    pub const fn stack_bytes_i386(self) -> u32 {
        match self {
            SpecArg::Int64 => 8,
            SpecArg::Long | SpecArg::Ptr | SpecArg::Wstr => 4,
        }
    }
}

/// One `@ stdcall` line of `authz.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StdcallExport {
    pub name: &'static str,
    pub args: &'static [SpecArg],
}

impl StdcallExport {
    /// Total i386 stdcall argument size (the `@N` decoration).
    pub fn stack_bytes_i386(&self) -> u32 {
        self.args.iter().map(|arg| arg.stack_bytes_i386()).sum()
    }
}

/// The `@ stdcall` exports of `authz.spec`, in spec order.
pub const AUTHZ_SPEC_STDCALL_EXPORTS: &[StdcallExport] = &[
    StdcallExport {
        name: "AuthzAccessCheck",
        args: &[Long, Long, Ptr, Long, Ptr, Ptr, Long, Ptr, Ptr],
    },
    StdcallExport {
        name: "AuthzFreeContext",
        args: &[Long],
    },
    StdcallExport {
        name: "AuthzFreeResourceManager",
        args: &[Ptr],
    },
    StdcallExport {
        name: "AuthzInitializeContextFromSid",
        args: &[Long, Ptr, Long, Ptr, Int64, Ptr, Ptr],
    },
    StdcallExport {
        name: "AuthzInitializeContextFromToken",
        args: &[Long, Long, Long, Ptr, Int64, Ptr, Ptr],
    },
    StdcallExport {
        name: "AuthzInitializeResourceManager",
        args: &[Long, Ptr, Ptr, Ptr, Wstr, Ptr],
    },
    StdcallExport {
        name: "AuthzInstallSecurityEventSource",
        args: &[Long, Ptr],
    },
];

/// How an export is declared in `authz.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    /// A `@ stdcall` function implemented by `authz.c`.
    Stdcall,
    /// An unimplemented `@ stub` which raises Wine's stub exception.
    Stub,
}

/// One export in `authz.spec`, in spec order, including its ordinal and import policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub kind: ExportKind,
    pub args: &'static [SpecArg],
    /// `true` when winebuild marks the export `PRIVATE` in the import-library definition.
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

/// All 42 exports from Wine 11.22 `authz.spec`, with their automatic ordinals.
pub const AUTHZ_EXPORTS: &[Export] = &[
    stdcall(
        1,
        "AuthzAccessCheck",
        &[Long, Long, Ptr, Long, Ptr, Ptr, Long, Ptr, Ptr],
    ),
    stub(2, "AuthzAddSidsToContext"),
    stub(3, "AuthzCachedAccessCheck"),
    stub(4, "AuthzEnumerateSecurityEventSources"),
    stub(5, "AuthzEvaluateSacl"),
    stub(6, "AuthzFreeAuditEvent"),
    stdcall(7, "AuthzFreeContext", &[Long]),
    stub(8, "AuthzFreeHandle"),
    stdcall(9, "AuthzFreeResourceManager", &[Ptr]),
    stub(10, "AuthzGetInformationFromContext"),
    stub(11, "AuthzInitializeContextFromAuthzContext"),
    stdcall(
        12,
        "AuthzInitializeContextFromSid",
        &[Long, Ptr, Long, Ptr, Int64, Ptr, Ptr],
    ),
    stdcall(
        13,
        "AuthzInitializeContextFromToken",
        &[Long, Long, Long, Ptr, Int64, Ptr, Ptr],
    ),
    stub(14, "AuthzInitializeObjectAccessAuditEvent"),
    stub(15, "AuthzInitializeObjectAccessAuditEvent2"),
    stdcall(
        16,
        "AuthzInitializeResourceManager",
        &[Long, Ptr, Ptr, Ptr, Wstr, Ptr],
    ),
    stdcall(17, "AuthzInstallSecurityEventSource", &[Long, Ptr]),
    stub(18, "AuthzOpenObjectAudit"),
    stub(19, "AuthzRegisterSecurityEventSource"),
    stub(20, "AuthzReportSecurityEvent"),
    stub(21, "AuthzReportSecurityEventFromParams"),
    stub(22, "AuthzUninstallSecurityEventSource"),
    stub(23, "AuthzUnregisterSecurityEventSource"),
    stub(24, "AuthziAllocateAuditParams"),
    stub(25, "AuthziCheckContextMembership"),
    stub(26, "AuthziFreeAuditEventType"),
    stub(27, "AuthziFreeAuditParams"),
    stub(28, "AuthziFreeAuditQueue"),
    stub(29, "AuthziGenerateAdminAlertAuditW"),
    stub(30, "AuthziInitializeAuditEvent"),
    stub(31, "AuthziInitializeAuditEventType"),
    stub(32, "AuthziInitializeAuditParams"),
    stub(33, "AuthziInitializeAuditParamsFromArray"),
    stub(34, "AuthziInitializeAuditParamsWithRM"),
    stub(35, "AuthziInitializeAuditQueue"),
    stub(36, "AuthziInitializeContextFromSid"),
    stub(37, "AuthziLogAuditEvent"),
    stub(38, "AuthziModifyAuditEvent2"),
    stub(39, "AuthziModifyAuditEvent"),
    stub(40, "AuthziModifyAuditEventType"),
    stub(41, "AuthziModifyAuditQueue"),
    stub(42, "AuthziSourceAudit"),
];

/// Classification of a name in `authz.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecExport {
    Stdcall(&'static StdcallExport),
    Stub,
}

/// Looks `name` up (case-sensitively) in the spec's export table.
pub fn authz_spec_export(name: &str) -> Option<SpecExport> {
    if let Some(export) = AUTHZ_SPEC_STDCALL_EXPORTS
        .iter()
        .find(|entry| entry.name == name)
    {
        return Some(SpecExport::Stdcall(export));
    }
    AUTHZ_SPEC_STUB_EXPORTS
        .contains(&name)
        .then_some(SpecExport::Stub)
}

/// Looks up the PE ordinal for an exported name, or returns `None` for an unknown name.
pub fn authz_export_ordinal(name: &str) -> Option<u16> {
    AUTHZ_EXPORTS
        .iter()
        .find(|entry| entry.name == name)
        .map(|entry| entry.ordinal)
}

/// Looks up the export at a PE ordinal.
pub fn authz_export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    AUTHZ_EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}

/// The ordinal of an entry available through an ordinary Wine import library.
pub fn authz_import_ordinal(name: &str) -> Option<u16> {
    AUTHZ_EXPORTS
        .iter()
        .find(|entry| entry.name == name && !entry.private)
        .map(|entry| entry.ordinal)
}

/// Result of invoking an export by name or ordinal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallOutcome<'a> {
    /// The export returned this `BOOL`.
    Returned(bool),
    /// The export is an `@ stub`; Wine raises this exception instead of returning.
    Exception(StubException<'a>),
}

/// Errors from name- and ordinal-based export dispatch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthzError {
    /// The name is not an export in `authz.spec`.
    UnknownExport { name: String },
    /// The ordinal is not an export in `authz.spec`.
    UnknownOrdinal { ordinal: u16 },
}

impl fmt::Display for AuthzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthzError::UnknownExport { name } => {
                write!(f, "`{name}` is not an export of authz.dll")
            }
            AuthzError::UnknownOrdinal { ordinal } => {
                write!(f, "ordinal {ordinal} is not an export of authz.dll")
            }
        }
    }
}

impl std::error::Error for AuthzError {}

/// Invokes the export `name`: stdcall exports set last error to `ERROR_CALL_NOT_IMPLEMENTED`
/// and return `FALSE`; `@ stub` exports yield Wine's exception and preserve last error.
pub fn authz_export_call<'a>(
    name: &'a str,
    last_error: &mut u32,
) -> Result<CallOutcome<'a>, AuthzError> {
    match authz_spec_export(name) {
        Some(SpecExport::Stdcall(_)) => {
            *last_error = ERROR_CALL_NOT_IMPLEMENTED;
            Ok(CallOutcome::Returned(false))
        }
        Some(SpecExport::Stub) => Ok(CallOutcome::Exception(authz_spec_unimplemented_stub(name))),
        None => Err(AuthzError::UnknownExport {
            name: name.to_string(),
        }),
    }
}

/// Invokes the export at `ordinal` with the same semantics as [`authz_export_call`].
pub fn authz_export_call_ordinal(
    ordinal: u16,
    last_error: &mut u32,
) -> Result<CallOutcome<'static>, AuthzError> {
    match authz_export_by_ordinal(ordinal) {
        Some(export) if export.kind == ExportKind::Stdcall => {
            *last_error = ERROR_CALL_NOT_IMPLEMENTED;
            Ok(CallOutcome::Returned(false))
        }
        Some(export) => Ok(CallOutcome::Exception(authz_spec_unimplemented_stub(
            export.name,
        ))),
        None => Err(AuthzError::UnknownOrdinal { ordinal }),
    }
}
