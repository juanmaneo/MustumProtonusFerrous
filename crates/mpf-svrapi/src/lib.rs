//! Portable export/exception model of Wine 11.22 `dlls/svrapi` (`Makefile.in` and `svrapi.spec`).
//!
//! All twenty exports are unknown-signature code stubs, not working server/network APIs.
//! Winebuild routes them to `__wine_spec_unimplemented_stub` in `libs/winecrt0/stub.c`.
//! That pinned shared helper loops on imported `RaiseException`, not `RtlRaiseException`,
//! and has no `FIXME` logger; Wine's exception dispatcher may emit diagnostics instead.
//!
//! The separate [native runtime](../../mpf-svrapi-runtime/PORTING.md) implements x86/x64 entry,
//! raising stubs and image validation. This model returns records; its constants/tests are
//! not native ABI/SEH, default-entry or loader-policy proof. Paired native validation remains
//! pending main's integrated live runs.
//!
//! Unlike msdelta/xpssvcs, svrapi's Makefile has no `--prefer-native`: native positive images
//! require bit 0x10 clear. Default system-directory competition selects builtin for the
//! source-clear builtin; toggling the candidate's bit does not determine the default winner.
//! The model omits these image/loader semantics and the default winecrt0 entry's attach-only
//! `DisableThreadLibraryCalls`, ignored result/reserved pointer and unconditional TRUE.
pub const MODULE: &str = "svrapi.dll";
pub const EXPORT_DECLARATIONS: usize = 20;
pub const STUB_DECLARATIONS: usize = 20;

/// Named `@stub` exports declared by the pinned `dlls/svrapi/svrapi.spec`, in order.
pub const STUB_EXPORTS: [&str; 20] = [
    "NetAccessAdd",
    "NetAccessCheck",
    "NetAccessDel",
    "NetAccessEnum",
    "NetAccessGetInfo",
    "NetAccessGetUserPerms",
    "NetAccessSetInfo",
    "NetConnectionEnum",
    "NetFileClose",
    "NetFileEnum",
    "NetSecurityGetInfo",
    "NetServerGetInfo",
    "NetSessionDel",
    "NetSessionEnum",
    "NetSessionGetInfo",
    "NetShareAdd",
    "NetShareDel",
    "NetShareEnum",
    "NetShareGetInfo",
    "NetShareSetInfo",
];

/// `EXCEPTION_WINE_STUB` from Wine's `include/winternl.h`.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// `EXCEPTION_NONCONTINUABLE` from Wine's `include/winnt.h`.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x01;

/// Modeled code, flags and string payload from Wine's unimplemented spec-stub helper.
/// OS-created exception-record fields and native exception delivery are not represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models the record from `libs/winecrt0/stub.c` for a spec `@stub` export.
/// Unlike the native helper's `RaiseException` retry loop, this returns a Rust value.
pub fn wine_spec_unimplemented_stub(module: &'static str, function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: 2,
        module,
        function,
    }
}

/// Returns the modeled stub exception for a named export, or `None` for an unknown name.
pub fn stub_for_export(name: &str) -> Option<StubException> {
    STUB_EXPORTS
        .iter()
        .copied()
        .find(|export| *export == name)
        .map(|function| wine_spec_unimplemented_stub(MODULE, function))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "svrapi.dll");
        assert_eq!((EXPORT_DECLARATIONS, STUB_DECLARATIONS), (20, 20));
        assert_eq!(STUB_EXPORTS.len(), EXPORT_DECLARATIONS);
        assert_eq!(STUB_EXPORTS.len(), STUB_DECLARATIONS);
    }

    #[test]
    fn every_named_export_maps_to_a_stub_record() {
        for function in STUB_EXPORTS {
            assert_eq!(
                stub_for_export(function),
                Some(wine_spec_unimplemented_stub(MODULE, function)),
                "export {function}"
            );
        }
    }

    #[test]
    fn lookup_is_case_sensitive_and_rejects_unknown_names() {
        assert_eq!(stub_for_export("netaccessadd"), None);
        assert_eq!(stub_for_export("NotAnExport"), None);
    }
}
