//! `mpf-conformance` binary: runs all seeded conformance cases, exits 1 if
//! any fail. The Phase 2 gate: `cargo run -p mpf-conformance`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = mpf_conformance::oracle::Runtime::from_env();
    ExitCode::from(mpf_conformance::cli(&args, &runtime))
}
