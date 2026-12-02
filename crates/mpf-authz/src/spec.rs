//! The export table of Wine's `dlls/authz/authz.spec` and name-based dispatch over it.
//!
//! The seven `@ stdcall` entries carry the argument types written in the spec file; the
//! 35 `@ stub` entries are listed in [`crate::AUTHZ_SPEC_STUB_EXPORTS`].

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
        self.args.iter().map(|a| a.stack_bytes_i386()).sum()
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

/// Classification of a name in `authz.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecExport {
    Stdcall(&'static StdcallExport),
    Stub,
}

/// Looks `name` up (case-sensitively) in the spec's export table.
pub fn authz_spec_export(name: &str) -> Option<SpecExport> {
    if let Some(export) = AUTHZ_SPEC_STDCALL_EXPORTS.iter().find(|e| e.name == name) {
        return Some(SpecExport::Stdcall(export));
    }
    AUTHZ_SPEC_STUB_EXPORTS
        .contains(&name)
        .then_some(SpecExport::Stub)
}

/// Result of invoking an export by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallOutcome<'a> {
    /// The export returned this `BOOL`.
    Returned(bool),
    /// The export is an `@ stub`; Wine raises this exception instead of returning.
    Exception(StubException<'a>),
}

/// Errors from [`authz_export_call`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthzError {
    /// The name is not an export in `authz.spec`.
    UnknownExport { name: String },
}

impl fmt::Display for AuthzError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthzError::UnknownExport { name } => {
                write!(f, "`{name}` is not an export of authz.dll")
            }
        }
    }
}

impl std::error::Error for AuthzError {}

/// Invokes the export `name`: stdcall exports set the last error to
/// `ERROR_CALL_NOT_IMPLEMENTED` and return `FALSE`; `@ stub` exports yield the Wine stub exception
/// and leave the last error untouched.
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
