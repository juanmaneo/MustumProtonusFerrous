//! Live Wine oracle for `mf3216.dll`: runs the real Wine build's `stubprobe.exe` and compares
//! its stdout with the port's model.
//!
//! What the live run proves:
//! - `LoadLibraryA("mf3216.dll")` succeeds. `stubprobe.exe` exits 1 when the load fails, so
//!   a zero exit status means the DLL attached, and the default `DllMain` returned TRUE.
//! - Both spec exports exist and raise `EXCEPTION_WINE_STUB` (code, flags, 2 parameters, module
//!   and function names), matching `export_stub`.
//!
//! What it does not prove: that `DisableThreadLibraryCalls` is called on attach (the probe
//! cannot observe it), nor the `DllMain` return value for reasons other than attach.
//!
//! The test fails if the oracle build is absent: a skipped oracle check would hide drift.

use mpf_mf3216::{dll_main, export_stub, DLL_PROCESS_ATTACH};
use std::path::PathBuf;
use std::process::Command;

fn probe_output() -> (bool, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("mf3216.dll")
        .args(["ConvertEmfToWmf", "Mf3216DllInitialize"])
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");
    let stdout = String::from_utf8(output.stdout).expect("probe stdout must be UTF-8");
    // Wine's Windows-side stdout writes CRLF; the rows are compared with LF.
    (output.status.success(), stdout.replace("\r\n", "\n"))
}

#[test]
fn live_wine_matches_export_stub_for_every_spec_export() {
    let (ok, stdout) = probe_output();
    assert!(
        ok,
        "probe must exit 0: LoadLibrary (DllMain attach TRUE) must succeed"
    );
    assert!(
        dll_main(DLL_PROCESS_ATTACH).ret,
        "the model must accept process attach"
    );
    let oracle_rows = concat!(
        "ConvertEmfToWmf code=0x80000100 flags=0x1 n=2 module=[mf3216.dll] function=[ConvertEmfToWmf]\n",
        "Mf3216DllInitialize code=0x80000100 flags=0x1 n=2 module=[mf3216.dll] function=[Mf3216DllInitialize]\n",
    );
    assert_eq!(
        stdout, oracle_rows,
        "live Wine must reproduce the recorded oracle rows"
    );
    let expected: String = ["ConvertEmfToWmf", "Mf3216DllInitialize"]
        .iter()
        .map(|name| {
            let exc = export_stub(name);
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n=2 module=[{}] function=[{}]\n",
                exc.code, exc.flags, exc.module, exc.function
            )
        })
        .collect();
    assert_eq!(
        oracle_rows, expected,
        "recorded Wine rows must equal the modelled stub exceptions"
    );
}
