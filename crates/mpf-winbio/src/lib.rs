//! Safe model of Wine's spec-only `winbio.dll` exports.
//!
//! Source pin: Wine 11.22, commit `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//! `dlls/winbio/{winbio.spec,Makefile.in}` declares 72 auto-ordinal `@ stub`
//! exports and two explicitly numbered, still-named stubs: ordinal 1 is
//! `WinBioNotifyPasswordChange`, ordinal 2 is `_BioLogonIdentifiedUser` (not NONAME).
//! The single leading underscore is part of the exact export and payload name.
//!
//! Shared `libs/winecrt0/stub.c` supplies the native behavior: imported
//! `RaiseException(0x80000100, 1, 2, args)` with module/function string pointers,
//! retrying forever if it returns. This is not `RtlRaiseException` or a logger.
//! The default `libs/winecrt0/dll_main.c` BOOL entry calls
//! `DisableThreadLibraryCalls` only on process attach, ignores its result and
//! the reserved pointer, and always returns TRUE. There is no biometric backend,
//! module C implementation, resource or `--prefer-native` source flag.
//!
//! This portable model returns exception records instead of raising or executing
//! a native entry point. Its constants and records do not prove native ABI, SEH
//! or loader behavior; portable omissions are not native omissions. See the
//! [native runtime and builder contract](../../mpf-winbio-runtime/PORTING.md)
//! for image requirements, observed baselines and pending fresh-native pairing.

/// The DLL module name embedded in Wine's stub exception record.
pub const MODULE: &str = "winbio.dll";

/// Number of exports declared by `winbio.spec` and present in each supported PE image.
pub const EXPORT_DECLARATIONS: usize = 74;
/// Number of `@ stub` lines in `winbio.spec`.
pub const AT_STUB_DECLARATIONS: usize = 72;
/// Number of explicitly numbered stub lines in `winbio.spec`.
pub const ORDINAL_STUB_DECLARATIONS: usize = 2;
/// Total number of stub declarations, including explicit-ordinal declarations.
pub const STUB_DECLARATIONS: usize = AT_STUB_DECLARATIONS + ORDINAL_STUB_DECLARATIONS;
/// Number of source inputs in the Wine module directory.
pub const BUILD_INPUTS: usize = 2;
/// Source inputs in the Wine module directory.
pub const BUILD_INPUT_FILES: [&str; BUILD_INPUTS] = ["winbio.spec", "Makefile.in"];

/// Wine's exception code for an unimplemented spec export.
pub const EXCEPTION_WINE_STUB: u32 = 0x8000_0100;
/// The exception is not continuable.
pub const EXCEPTION_NONCONTINUABLE: u32 = 0x0000_0001;
/// Stub exceptions carry the module and function name as their two parameters.
pub const EXCEPTION_PARAMETER_COUNT: u32 = 2;

/// A name and ordinal from the shared x86 and x86-64 export table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
}

/// A PE architecture represented by the Wine module's export inventory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Architecture {
    X86,
    X86_64,
}

/// Source-derived PE and export-table metadata represented by the portable model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArchitectureInfo {
    pub architecture: Architecture,
    /// COFF machine value (`IMAGE_FILE_MACHINE_I386` or `IMAGE_FILE_MACHINE_AMD64`).
    pub machine: u16,
    /// Optional-header magic (`PE32` or `PE32+`).
    pub optional_header_magic: u16,
    pub ordinal_base: u16,
    pub function_count: usize,
    pub named_export_count: usize,
}

/// Modeled x86 and x86-64 PE layouts, not native execution proof.
/// Both architectures use [`EXPORTS`] unchanged.
pub const ARCHITECTURES: [ArchitectureInfo; 2] = [
    ArchitectureInfo {
        architecture: Architecture::X86,
        machine: 0x014c,
        optional_header_magic: 0x010b,
        ordinal_base: 1,
        function_count: EXPORT_DECLARATIONS,
        named_export_count: EXPORT_DECLARATIONS,
    },
    ArchitectureInfo {
        architecture: Architecture::X86_64,
        machine: 0x8664,
        optional_header_magic: 0x020b,
        ordinal_base: 1,
        function_count: EXPORT_DECLARATIONS,
        named_export_count: EXPORT_DECLARATIONS,
    },
];

/// The complete export table, ordered by ordinal. The first two ordinals are explicit in
/// `winbio.spec`; the remaining ordinals follow the 72 `@ stub` declarations in source order.
pub const EXPORTS: [Export; EXPORT_DECLARATIONS] = [
    Export {
        ordinal: 1,
        name: "WinBioNotifyPasswordChange",
    },
    Export {
        ordinal: 2,
        name: "_BioLogonIdentifiedUser",
    },
    Export {
        ordinal: 3,
        name: "WinBioAcquireFocus",
    },
    Export {
        ordinal: 4,
        name: "WinBioAsyncEnumBiometricUnits",
    },
    Export {
        ordinal: 5,
        name: "WinBioAsyncEnumDatabases",
    },
    Export {
        ordinal: 6,
        name: "WinBioAsyncEnumServiceProviders",
    },
    Export {
        ordinal: 7,
        name: "WinBioAsyncMonitorFrameworkChanges",
    },
    Export {
        ordinal: 8,
        name: "WinBioAsyncOpenFramework",
    },
    Export {
        ordinal: 9,
        name: "WinBioAsyncOpenSession",
    },
    Export {
        ordinal: 10,
        name: "WinBioCancel",
    },
    Export {
        ordinal: 11,
        name: "WinBioCaptureSample",
    },
    Export {
        ordinal: 12,
        name: "WinBioCaptureSampleWithCallback",
    },
    Export {
        ordinal: 13,
        name: "WinBioCloseFramework",
    },
    Export {
        ordinal: 14,
        name: "WinBioCloseSession",
    },
    Export {
        ordinal: 15,
        name: "WinBioControlUnit",
    },
    Export {
        ordinal: 16,
        name: "WinBioControlUnitPrivileged",
    },
    Export {
        ordinal: 17,
        name: "WinBioDeleteTemplate",
    },
    Export {
        ordinal: 18,
        name: "WinBioDiscardTicket",
    },
    Export {
        ordinal: 19,
        name: "WinBioEnrollAuthorize",
    },
    Export {
        ordinal: 20,
        name: "WinBioEnrollBegin",
    },
    Export {
        ordinal: 21,
        name: "WinBioEnrollCapture",
    },
    Export {
        ordinal: 22,
        name: "WinBioEnrollCaptureWithCallback",
    },
    Export {
        ordinal: 23,
        name: "WinBioEnrollCommit",
    },
    Export {
        ordinal: 24,
        name: "WinBioEnrollDiscard",
    },
    Export {
        ordinal: 25,
        name: "WinBioEnrollRevoke",
    },
    Export {
        ordinal: 26,
        name: "WinBioEnrollSelect",
    },
    Export {
        ordinal: 27,
        name: "WinBioEnumBiometricUnits",
    },
    Export {
        ordinal: 28,
        name: "WinBioEnumDatabases",
    },
    Export {
        ordinal: 29,
        name: "WinBioEnumEnrollments",
    },
    Export {
        ordinal: 30,
        name: "WinBioEnumServiceProviders",
    },
    Export {
        ordinal: 31,
        name: "WinBioFree",
    },
    Export {
        ordinal: 32,
        name: "WinBioGetCredentialState",
    },
    Export {
        ordinal: 33,
        name: "WinBioGetCredentialWithTicket",
    },
    Export {
        ordinal: 34,
        name: "WinBioGetDomainLogonSetting",
    },
    Export {
        ordinal: 35,
        name: "WinBioGetEnabledSetting",
    },
    Export {
        ordinal: 36,
        name: "WinBioGetEnrolledFactors",
    },
    Export {
        ordinal: 37,
        name: "WinBioGetGestureMetadata",
    },
    Export {
        ordinal: 38,
        name: "WinBioGetLastBioUseTime",
    },
    Export {
        ordinal: 39,
        name: "WinBioGetLogonSetting",
    },
    Export {
        ordinal: 40,
        name: "WinBioGetPolicyProtectionSupport",
    },
    Export {
        ordinal: 41,
        name: "WinBioGetProperty",
    },
    Export {
        ordinal: 42,
        name: "WinBioGetProtectionPolicy",
    },
    Export {
        ordinal: 43,
        name: "WinBioIdentify",
    },
    Export {
        ordinal: 44,
        name: "WinBioIdentifyAndReleaseTicket",
    },
    Export {
        ordinal: 45,
        name: "WinBioIdentifyWithCallback",
    },
    Export {
        ordinal: 46,
        name: "WinBioLocateSensor",
    },
    Export {
        ordinal: 47,
        name: "WinBioLocateSensorWithCallback",
    },
    Export {
        ordinal: 48,
        name: "WinBioLockUnit",
    },
    Export {
        ordinal: 49,
        name: "WinBioLogonIdentifiedUser",
    },
    Export {
        ordinal: 50,
        name: "WinBioMonitorPresence",
    },
    Export {
        ordinal: 51,
        name: "WinBioNgcAuthorizeEnrollment",
    },
    Export {
        ordinal: 52,
        name: "WinBioNgcCloseAuthorizationSession",
    },
    Export {
        ordinal: 53,
        name: "WinBioNgcGetAuthorizationWithTicket",
    },
    Export {
        ordinal: 54,
        name: "WinBioNgcOpenAuthorizationSession",
    },
    Export {
        ordinal: 55,
        name: "WinBioOpenSession",
    },
    Export {
        ordinal: 56,
        name: "WinBioProtectData",
    },
    Export {
        ordinal: 57,
        name: "WinBioProtectDataWithPolicy",
    },
    Export {
        ordinal: 58,
        name: "WinBioRegisterEventMonitor",
    },
    Export {
        ordinal: 59,
        name: "WinBioRegisterServiceMonitor",
    },
    Export {
        ordinal: 60,
        name: "WinBioReleaseFocus",
    },
    Export {
        ordinal: 61,
        name: "WinBioRemoveAllCredentials",
    },
    Export {
        ordinal: 62,
        name: "WinBioRemoveAllDomainCredentials",
    },
    Export {
        ordinal: 63,
        name: "WinBioRemoveCredential",
    },
    Export {
        ordinal: 64,
        name: "WinBioSetCredential",
    },
    Export {
        ordinal: 65,
        name: "WinBioSetMSACredential",
    },
    Export {
        ordinal: 66,
        name: "WinBioSetProperty",
    },
    Export {
        ordinal: 67,
        name: "WinBioUnlockUnit",
    },
    Export {
        ordinal: 68,
        name: "WinBioUnprotectData",
    },
    Export {
        ordinal: 69,
        name: "WinBioUnregisterEventMonitor",
    },
    Export {
        ordinal: 70,
        name: "WinBioUnregisterServiceMonitor",
    },
    Export {
        ordinal: 71,
        name: "WinBioVerify",
    },
    Export {
        ordinal: 72,
        name: "WinBioVerifyAndReleaseTicket",
    },
    Export {
        ordinal: 73,
        name: "WinBioVerifyWithCallback",
    },
    Export {
        ordinal: 74,
        name: "WinBioWait",
    },
];

/// The exception Wine raises when one of these exports is called.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StubException {
    pub code: u32,
    pub flags: u32,
    pub number_parameters: u32,
    pub module: &'static str,
    pub function: &'static str,
}

/// Models calling a named export. Names use the case-sensitive spelling in the PE export table.
pub fn export_stub(name: &str) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.name == name)
        .map(|export| stub_exception(export.name))
}

/// Models calling an export by its PE ordinal.
pub fn export_stub_by_ordinal(ordinal: u16) -> Option<StubException> {
    EXPORTS
        .iter()
        .find(|export| export.ordinal == ordinal)
        .map(|export| stub_exception(export.name))
}

fn stub_exception(function: &'static str) -> StubException {
    StubException {
        code: EXCEPTION_WINE_STUB,
        flags: EXCEPTION_NONCONTINUABLE,
        number_parameters: EXCEPTION_PARAMETER_COUNT,
        module: MODULE,
        function,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn source_contract_and_inventory_sizes() {
        assert_eq!(MODULE, "winbio.dll");
        assert_eq!(BUILD_INPUT_FILES, ["winbio.spec", "Makefile.in"]);
        assert_eq!(
            (
                EXPORT_DECLARATIONS,
                AT_STUB_DECLARATIONS,
                ORDINAL_STUB_DECLARATIONS,
                STUB_DECLARATIONS,
                BUILD_INPUTS,
            ),
            (74, 72, 2, 74, 2)
        );
        assert_eq!(EXPORTS.len(), EXPORT_DECLARATIONS);
    }

    #[test]
    fn export_inventory_is_unique_and_contiguous_by_ordinal() {
        let names: HashSet<_> = EXPORTS.iter().map(|export| export.name).collect();
        assert_eq!(names.len(), EXPORTS.len());
        for (index, export) in EXPORTS.iter().enumerate() {
            assert_eq!(usize::from(export.ordinal), index + 1);
        }
        assert_eq!(
            &EXPORTS[..2],
            &[
                Export {
                    ordinal: 1,
                    name: "WinBioNotifyPasswordChange"
                },
                Export {
                    ordinal: 2,
                    name: "_BioLogonIdentifiedUser"
                },
            ]
        );
    }

    #[test]
    fn every_export_has_the_same_stub_exception_contract() {
        for export in EXPORTS {
            let expected = StubException {
                code: EXCEPTION_WINE_STUB,
                flags: EXCEPTION_NONCONTINUABLE,
                number_parameters: EXCEPTION_PARAMETER_COUNT,
                module: MODULE,
                function: export.name,
            };
            assert_eq!(export_stub(export.name), Some(expected));
            assert_eq!(export_stub_by_ordinal(export.ordinal), Some(expected));
        }
        assert_eq!(export_stub("winbiowait"), None);
        assert_eq!(export_stub_by_ordinal(0), None);
        assert_eq!(export_stub_by_ordinal(75), None);
    }

    #[test]
    fn architecture_metadata_matches_the_two_pe_formats() {
        assert_eq!(
            ARCHITECTURES,
            [
                ArchitectureInfo {
                    architecture: Architecture::X86,
                    machine: 0x014c,
                    optional_header_magic: 0x010b,
                    ordinal_base: 1,
                    function_count: 74,
                    named_export_count: 74,
                },
                ArchitectureInfo {
                    architecture: Architecture::X86_64,
                    machine: 0x8664,
                    optional_header_magic: 0x020b,
                    ordinal_base: 1,
                    function_count: 74,
                    named_export_count: 74,
                },
            ]
        );
    }
}
