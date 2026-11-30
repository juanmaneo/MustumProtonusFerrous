//! Source-grounded subset of Wine's `dlls/msacm.dll16/msacm.c` and `msacm.dll16.spec`.
//!
//! Ported:
//! - `DllEntryPoint16` (ordinal 3): returns `TRUE` regardless of its arguments.
//! - `acmMetrics16` (ordinal 8): a NULL handle forwards to the 32-bit `acmMetrics`; any other
//!   handle sets `ERROR_CALL_NOT_IMPLEMENTED` and fails with `MMSYSERR_ERROR`.
//! - `acmDriverMessage16` (ordinal 16): sets `ERROR_CALL_NOT_IMPLEMENTED` and returns 0.
//! - The shared not-implemented failure of the 26 `ACM*16` stubs that set
//!   `ERROR_CALL_NOT_IMPLEMENTED` and return `MMSYSERR_ERROR`.
//! - The ordinal, name, and behavior table for all 40 exports listed in `msacm.dll16.spec`.
//!
//! Skipped:
//! - `acmGetVersion16` (ordinal 7) and the NULL-handle path of `acmMetrics16` forward to 32-bit
//!   msacm APIs whose results are outside this component. They are classified as `Forward` and
//!   reported as such, but their results are not modeled.
//! - The 26 stub bodies are represented by one shared helper and `Stub` table entries rather than
//!   26 separate functions. Their parameters only feed FIXME tracing, which is omitted.
//! - Win16 structures and callback typedefs from `wineacm16.h` (`ACMDRIVERDETAILS16`,
//!   `ACMFORMATCHOOSE16`, and so on) are not marshalled.
//! - The 10 spec-only exports (`WEP`, `DRIVERPROC`, `___EXPORTEDSTUB`, and `ACMAPPLICATIONEXIT`
//!   through `ACMCHOOSEFORMAT`) have no body in `msacm.c`; they are recorded as `SpecOnly` with
//!   no modeled behavior.
//! - Wine's debug channel and `SetLastError` plumbing are modeled only as writes to a caller-owned
//!   `u32` last-error value.

/// Win32 `TRUE` as returned by `DllEntryPoint16`.
pub const TRUE: i32 = 1;
/// `MMSYSERR_BASE + 1` from `mmsystem.h`, the `MMRESULT16` failure value used by the stubs.
pub const MMSYSERR_ERROR: u16 = 1;
/// `ERROR_CALL_NOT_IMPLEMENTED` from `winerror.h`.
pub const ERROR_CALL_NOT_IMPLEMENTED: u32 = 120;

/// What the C source does for an export listed in `msacm.dll16.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    /// `DllEntryPoint16`: returns `TRUE`.
    Entry,
    /// Forwards to a 32-bit msacm API whose result is not modeled here.
    Forward,
    /// `acmMetrics16`: forwards for a NULL handle, otherwise not implemented.
    SemiStub,
    /// `acmDriverMessage16`: not implemented, returns 0.
    ZeroStub,
    /// Not implemented: sets `ERROR_CALL_NOT_IMPLEMENTED` and returns `MMSYSERR_ERROR`.
    Stub,
    /// Spec-only export with no body in `msacm.c`.
    SpecOnly,
}

/// One row of the spec's export table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub behavior: Behavior,
}

/// Every export listed in `msacm.dll16.spec`, in spec order.
pub static EXPORTS: [Export; 40] = [
    Export {
        ordinal: 1,
        name: "WEP",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 2,
        name: "DRIVERPROC",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 3,
        name: "DllEntryPoint16",
        behavior: Behavior::Entry,
    },
    Export {
        ordinal: 4,
        name: "___EXPORTEDSTUB",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 7,
        name: "acmGetVersion16",
        behavior: Behavior::Forward,
    },
    Export {
        ordinal: 8,
        name: "acmMetrics16",
        behavior: Behavior::SemiStub,
    },
    Export {
        ordinal: 10,
        name: "acmDriverEnum16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 11,
        name: "acmDriverDetails16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 12,
        name: "acmDriverAdd16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 13,
        name: "acmDriverRemove16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 14,
        name: "acmDriverOpen16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 15,
        name: "acmDriverClose16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 16,
        name: "acmDriverMessage16",
        behavior: Behavior::ZeroStub,
    },
    Export {
        ordinal: 17,
        name: "acmDriverID16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 18,
        name: "acmDriverPriority16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 30,
        name: "acmFormatTagDetails16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 31,
        name: "acmFormatTagEnum16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 40,
        name: "acmFormatChoose16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 41,
        name: "acmFormatDetails16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 42,
        name: "acmFormatEnum16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 45,
        name: "acmFormatSuggest16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 50,
        name: "acmFilterTagDetails16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 51,
        name: "acmFilterTagEnum16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 60,
        name: "acmFilterChoose16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 61,
        name: "acmFilterDetails16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 62,
        name: "acmFilterEnum16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 70,
        name: "acmStreamOpen16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 71,
        name: "acmStreamClose16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 72,
        name: "acmStreamSize16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 75,
        name: "acmStreamConvert16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 76,
        name: "acmStreamReset16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 77,
        name: "acmStreamPrepareHeader16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 78,
        name: "acmStreamUnprepareHeader16",
        behavior: Behavior::Stub,
    },
    Export {
        ordinal: 150,
        name: "ACMAPPLICATIONEXIT",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 175,
        name: "ACMHUGEPAGELOCK",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 176,
        name: "ACMHUGEPAGEUNLOCK",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 200,
        name: "ACMOPENCONVERSION",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 201,
        name: "ACMCLOSECONVERSION",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 202,
        name: "ACMCONVERT",
        behavior: Behavior::SpecOnly,
    },
    Export {
        ordinal: 203,
        name: "ACMCHOOSEFORMAT",
        behavior: Behavior::SpecOnly,
    },
];

/// Look up a spec export by ordinal.
pub fn export(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.ordinal == ordinal)
}

/// Model `DllEntryPoint16`: the C body ignores all arguments and returns `TRUE`.
pub fn dll_entry_point16() -> i32 {
    TRUE
}

/// Result of `acmMetrics16` as far as this subset can model it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricsOutcome {
    /// NULL handle: the C source returns the 32-bit `acmMetrics(0, ...)` result, which is not modeled.
    Forward,
    /// Non-NULL handle: the `MMRESULT16` failure code after `ERROR_CALL_NOT_IMPLEMENTED` is set.
    Failed(u16),
}

/// Model `acmMetrics16` for the handle argument and last-error slot.
pub fn acm_metrics16(hao: u16, last_error: &mut u32) -> MetricsOutcome {
    if hao == 0 {
        MetricsOutcome::Forward
    } else {
        MetricsOutcome::Failed(not_implemented(last_error))
    }
}

/// Model `acmDriverMessage16`: not implemented, so it sets the last error and returns 0.
pub fn acm_driver_message16(last_error: &mut u32) -> isize {
    *last_error = ERROR_CALL_NOT_IMPLEMENTED;
    0
}

/// Shared failure of the `ACM*16` stubs: set `ERROR_CALL_NOT_IMPLEMENTED` and return `MMSYSERR_ERROR`.
pub fn not_implemented(last_error: &mut u32) -> u16 {
    *last_error = ERROR_CALL_NOT_IMPLEMENTED;
    MMSYSERR_ERROR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dll_entry_point_returns_true() {
        assert_eq!(dll_entry_point16(), TRUE);
        assert_eq!(dll_entry_point16(), 1);
    }

    #[test]
    fn metrics_with_null_handle_forwards_and_keeps_last_error() {
        let mut last_error = 7;

        assert_eq!(acm_metrics16(0, &mut last_error), MetricsOutcome::Forward);
        assert_eq!(last_error, 7);
    }

    #[test]
    fn metrics_with_handle_reports_not_implemented() {
        let mut last_error = 0;

        assert_eq!(
            acm_metrics16(0x1234, &mut last_error),
            MetricsOutcome::Failed(MMSYSERR_ERROR)
        );
        assert_eq!(last_error, ERROR_CALL_NOT_IMPLEMENTED);
    }

    #[test]
    fn driver_message_returns_zero_and_reports_not_implemented() {
        let mut last_error = 0;

        assert_eq!(acm_driver_message16(&mut last_error), 0);
        assert_eq!(last_error, 120);
    }

    #[test]
    fn not_implemented_sets_error_and_returns_mmsyserr_error() {
        let mut last_error = 0;

        assert_eq!(not_implemented(&mut last_error), 1);
        assert_eq!(last_error, 120);
    }

    #[test]
    fn export_table_matches_spec_ordinals_in_order() {
        assert_eq!(EXPORTS.len(), 40);
        assert!(EXPORTS
            .windows(2)
            .all(|pair| pair[0].ordinal < pair[1].ordinal));
    }

    #[test]
    fn export_table_behavior_counts_match_the_c_source() {
        let count = |behavior: Behavior| EXPORTS.iter().filter(|e| e.behavior == behavior).count();

        assert_eq!(count(Behavior::Entry), 1);
        assert_eq!(count(Behavior::Forward), 1);
        assert_eq!(count(Behavior::SemiStub), 1);
        assert_eq!(count(Behavior::ZeroStub), 1);
        assert_eq!(count(Behavior::Stub), 26);
        assert_eq!(count(Behavior::SpecOnly), 10);
    }

    #[test]
    fn every_spec_ordinal_is_found_with_its_name_and_behavior() {
        for row in EXPORTS {
            assert_eq!(export(row.ordinal), Some(&row));
        }
        assert_eq!(export(3).map(|e| e.name), Some("DllEntryPoint16"));
        assert_eq!(export(8).map(|e| e.behavior), Some(Behavior::SemiStub));
        assert_eq!(export(16).map(|e| e.behavior), Some(Behavior::ZeroStub));
    }

    #[test]
    fn unlisted_ordinals_are_not_exports() {
        for ordinal in [0, 5, 6, 9, 19, 79, 149, 999] {
            assert_eq!(export(ordinal), None);
        }
    }
}
