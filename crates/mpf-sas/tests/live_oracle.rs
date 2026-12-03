//! Live-oracle checks for the ported sas export table and stub record.
//!
//! The expected values below come from live runs of the Wine oracle, not from C reasoning. The
//! runs were made on 2026-12-03 with `target/oracle/probes/stubprobe.c` (built as
//! `stubprobe.exe`), from the project root, for example:
//!
//! ```text
//! WINEPREFIX=$PWD/target/oracle/prefix WINEDEBUG=-all \
//!   WINEDLLPATH=$PWD/target/oracle/wine-build/dlls \
//!   timeout 60 $PWD/target/oracle/wine-build/wine \
//!   $PWD/target/oracle/probes/stubprobe.exe sas.dll SendSAS
//! ```
//!
//! Only stdout was read. The stderr line "unimplemented function sas.dll.SendSAS, aborting" is
//! expected and was ignored. The name lookups were one probe run per name, plus one run with two
//! names. The test does not run Wine; it only pins the captured output.

use mpf_sas::{export_kind, send_sas, ExportKind, StubException, EXPORTS};

/// Live row for `sas.dll SendSAS`:
/// `SendSAS code=0x80000100 flags=0x1 n=2 module=[sas.dll] function=[SendSAS]`.
const LIVE_SEND_SAS: StubException = StubException {
    code: 0x8000_0100,
    flags: 0x1,
    number_parameters: 2,
    module: "sas.dll",
    function: "SendSAS",
};

/// Names that the live probe reported as `<name> missing` for `sas.dll`, so `GetProcAddress`
/// returned NULL for each one.
const LIVE_MISSING: [&str; 6] = [
    "sendsas",
    "SENDSAS",
    "SendSA",
    "SendSAS2",
    "SendSAS2x",
    "__wine_spec_unimplemented_stub",
];

#[test]
fn live_send_sas_record_matches_the_port() {
    assert_eq!(send_sas(), LIVE_SEND_SAS);
}

#[test]
fn live_send_sas_is_the_only_stub_export() {
    assert_eq!(EXPORTS, [("SendSAS", ExportKind::Stub)]);
    assert_eq!(export_kind("SendSAS"), Some(ExportKind::Stub));
}

#[test]
fn live_missing_names_are_not_exports() {
    for name in LIVE_MISSING {
        assert_eq!(
            export_kind(name),
            None,
            "{name} is reported missing by the live oracle"
        );
    }
}
