//! Live Wine oracle for `wlanui.dll`'s six `@ stub` exports.
//!
//! `PUBLIC_EXPORTS` was taken from the supplied x86_64 DLL's public PE export-name table. The
//! test calls each name with `stubprobe.exe` and checks the actual stdout against the crate model.

use mpf_wlanui::{export_stub, EXPORTS, MODULE};
use std::path::PathBuf;
use std::process::{Command, Output};

const PUBLIC_MODULE: &str = "wlanui.dll";
const PUBLIC_EXPORTS: [&str; 6] = [
    "DllGetClassObject",
    "WLFreeProfile",
    "WLFreeProfileXml",
    "WLInvokeProfileUI",
    "WLInvokeProfileUIFromXMLFile",
    "WlanUIEditProfile",
];

fn probe_output() -> Output {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg(PUBLIC_MODULE)
        .args(PUBLIC_EXPORTS)
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable")
}

#[test]
fn live_wine_matches_every_named_stub_export() {
    assert_eq!(MODULE, PUBLIC_MODULE, "module name must match Makefile.in");
    assert_eq!(
        EXPORTS, PUBLIC_EXPORTS,
        "model exports must match the PE name table"
    );

    let output = probe_output();
    assert!(
        output.status.success(),
        "probe must load wlanui.dll and exit 0; stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout)
        .expect("probe stdout must be UTF-8")
        .replace("\r\n", "\n");
    let expected: String = PUBLIC_EXPORTS
        .iter()
        .map(|name| {
            let exception = export_stub(name)
                .unwrap_or_else(|| panic!("public export {name} is missing from the Rust model"));
            format!(
                "{name} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                exception.code,
                exception.flags,
                exception.number_parameters,
                exception.module,
                exception.function
            )
        })
        .collect();

    assert_eq!(
        stdout, expected,
        "live Wine output must match the stub model for every public named export"
    );
}
