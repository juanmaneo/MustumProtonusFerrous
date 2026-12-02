//! Port of the portable logic in Wine's `dlls/authz/authz.c`.
//!
//! Ported:
//! - The seven exports defined in `authz.c`. Each is a stub that calls
//!   `SetLastError(ERROR_CALL_NOT_IMPLEMENTED)` and returns `FALSE`:
//!   [`authz_initialize_resource_manager`], [`authz_free_resource_manager`],
//!   [`authz_install_security_event_source`], [`authz_access_check`],
//!   [`authz_free_context`], [`authz_initialize_context_from_sid`],
//!   [`authz_initialize_context_from_token`], and [`ERROR_CALL_NOT_IMPLEMENTED`].
//! - The export table of `dlls/authz/authz.spec`: the seven `@ stdcall` entries with their
//!   argument types ([`AUTHZ_SPEC_STDCALL_EXPORTS`]), the 35 `@ stub` names
//!   ([`AUTHZ_SPEC_STUB_EXPORTS`]), and name-based dispatch via [`authz_export_call`].

//!
//! Skipped:
//! - `FIXME` traces, and the `debugstr_w` and `%08lx:%08lx` LUID formatting: diagnostics only.
//! - Export arguments: the C stubs never read them, so the model takes only the last-error slot.
//! - Out-parameters (`handle`, `reply`, `access_check_result`, `client_context`): the stubs never write them.
//! - The `@ stub` entries have no Wine implementation to port. Their shared Wine behavior is
//!   represented by [`authz_spec_unimplemented_stub`], which returns the noncontinuable
//!   `EXCEPTION_WINE_STUB` record instead of raising it.

mod spec;
mod stub;
mod stubs;

pub use spec::{
    authz_export_call, authz_spec_export, AuthzError, CallOutcome, SpecArg, SpecExport,
    StdcallExport, AUTHZ_SPEC_STDCALL_EXPORTS,
};

pub use stub::{
    authz_spec_unimplemented_stub, is_authz_spec_stub, StubException, AUTHZ_SPEC_STUB_EXPORTS,
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB,
};

pub use stubs::{
    authz_access_check, authz_free_context, authz_free_resource_manager,
    authz_initialize_context_from_sid, authz_initialize_context_from_token,
    authz_initialize_resource_manager, authz_install_security_event_source,
    ERROR_CALL_NOT_IMPLEMENTED,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
