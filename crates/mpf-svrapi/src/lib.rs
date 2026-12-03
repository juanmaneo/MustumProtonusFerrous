//! Build-contract subset of Wine's `dlls/svrapi`; all declared exports are stubs.
pub const MODULE: &str = "svrapi.dll";
pub const EXPORT_DECLARATIONS: usize = 20;
pub const STUB_DECLARATIONS: usize = 20;

/// Named `@stub` exports exposed by the supplied Wine DLL.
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

/// The exception record raised by Wine's unimplemented spec-stub helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models `__wine_spec_unimplemented_stub`'s record for a spec `@stub` export.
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
