/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;

/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// Module name carried by Authz spec-file stubs.
pub const MODULE_FILE_NAME: &str = "authz.dll";

/// Authz exports declared with `@ stub` in Wine's `dlls/authz/authz.spec`.
pub const AUTHZ_SPEC_STUB_EXPORTS: &[&str] = &[
    "AuthzAddSidsToContext",
    "AuthzCachedAccessCheck",
    "AuthzEnumerateSecurityEventSources",
    "AuthzEvaluateSacl",
    "AuthzFreeAuditEvent",
    "AuthzFreeHandle",
    "AuthzGetInformationFromContext",
    "AuthzInitializeContextFromAuthzContext",
    "AuthzInitializeObjectAccessAuditEvent",
    "AuthzInitializeObjectAccessAuditEvent2",
    "AuthzOpenObjectAudit",
    "AuthzRegisterSecurityEventSource",
    "AuthzReportSecurityEvent",
    "AuthzReportSecurityEventFromParams",
    "AuthzUninstallSecurityEventSource",
    "AuthzUnregisterSecurityEventSource",
    "AuthziAllocateAuditParams",
    "AuthziCheckContextMembership",
    "AuthziFreeAuditEventType",
    "AuthziFreeAuditParams",
    "AuthziFreeAuditQueue",
    "AuthziGenerateAdminAlertAuditW",
    "AuthziInitializeAuditEvent",
    "AuthziInitializeAuditEventType",
    "AuthziInitializeAuditParams",
    "AuthziInitializeAuditParamsFromArray",
    "AuthziInitializeAuditParamsWithRM",
    "AuthziInitializeAuditQueue",
    "AuthziInitializeContextFromSid",
    "AuthziLogAuditEvent",
    "AuthziModifyAuditEvent2",
    "AuthziModifyAuditEvent",
    "AuthziModifyAuditEventType",
    "AuthziModifyAuditQueue",
    "AuthziSourceAudit",
];

/// Reports whether `function` is declared as an `@ stub` in Wine's Authz spec.
pub fn is_authz_spec_stub(function: &str) -> bool {
    AUTHZ_SPEC_STUB_EXPORTS.contains(&function)
}

/// The exception record raised by Wine for an unimplemented spec-file export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException<'a> {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    /// `ExceptionInformation[0]`: the module name.
    pub module: &'static str,
    /// `ExceptionInformation[1]`: the export name.
    pub function: &'a str,
}

/// Models the shared behavior of an `@ stub` entry in `authz.spec`.
///
/// Wine raises this noncontinuable exception and does not return; the Rust model returns the
/// exception record so callers can inspect the deterministic outcome.
pub fn authz_spec_unimplemented_stub(function: &str) -> StubException<'_> {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module: MODULE_FILE_NAME,
        function,
    }
}
