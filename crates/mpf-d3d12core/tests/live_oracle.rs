//! Live-oracle checks for the ported d3d12core exports.
//!
//! The expected values in `ORACLE_ROWS` were printed by a live run of the Wine oracle, not derived
//! from C reasoning. Command, run from the project root:
//!
//! ```text
//! WINEPREFIX=$PWD/target/oracle/prefix WINEDEBUG=-all WINEDLLPATH=$PWD/target/oracle/wine-build/dlls \
//!   timeout 60 $PWD/target/oracle/wine-build/wine $PWD/target/oracle/probes/stubprobe.exe \
//!   d3d12core.dll D3D12GetInterface D3D12SDKVersion
//! ```
//!
//! The rows are the probe's stdout, 2026-12-03. Its stderr is ignored.

use mpf_d3d12core::{d3d12_get_interface, d3d12_sdk_version, export_stub, StubException, EXPORTS};

/// One probe line: `<export> code=.. flags=.. n=.. module=[..] function=[..]`.
struct OracleRow {
    function: &'static str,
    code: u32,
    flags: u32,
    number_parameters: u32,
    module: &'static str,
}

impl OracleRow {
    fn record(&self) -> StubException {
        StubException {
            code: self.code,
            flags: self.flags,
            number_parameters: self.number_parameters,
            module: self.module,
            function: self.function,
        }
    }
}

const ORACLE_ROWS: [OracleRow; 2] = [
    OracleRow {
        function: "D3D12GetInterface",
        code: 0x8000_0100,
        flags: 0x1,
        number_parameters: 2,
        module: "d3d12core.dll",
    },
    OracleRow {
        function: "D3D12SDKVersion",
        code: 0x8000_0100,
        flags: 0x1,
        number_parameters: 2,
        module: "d3d12core.dll",
    },
];

#[test]
fn export_order_matches_oracle_rows() {
    assert_eq!(EXPORTS, ORACLE_ROWS.map(|row| row.function));
}

#[test]
fn helpers_match_oracle_rows() {
    assert_eq!(d3d12_get_interface(), ORACLE_ROWS[0].record());
    assert_eq!(d3d12_sdk_version(), ORACLE_ROWS[1].record());
}

#[test]
fn export_lookup_matches_oracle_rows() {
    for row in &ORACLE_ROWS {
        assert_eq!(
            export_stub(row.function),
            Some(row.record()),
            "{}",
            row.function
        );
    }
}
