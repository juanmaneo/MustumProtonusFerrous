//! Opt-in check (`MPF_APISETSCHEMA_RUNTIME_SOURCES=1`) that the source-owned
//! spec is the pinned Wine 11.22 file in `target/wine` and that the runtime's
//! `.apiset` section and COFF object equal the independent derivation.
//! Source hashes are audited by the live oracle.
use std::{env, ffi::OsStr, fs, path::Path};
#[allow(dead_code)]
#[path = "data/wine_sources.rs"]
mod wine_sources;

#[test]
fn source_owned_spec_and_section_match_pinned_wine() -> Result<(), String> {
    if env::var_os("MPF_APISETSCHEMA_RUNTIME_SOURCES").as_deref() != Some(OsStr::new("1")) {
        eprintln!(
            "skipped: set MPF_APISETSCHEMA_RUNTIME_SOURCES=1 with pinned target/wine sources"
        );
        return Ok(());
    }
    let cache = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/wine");
    let pinned =
        fs::read(cache.join("dlls/apisetschema/apisetschema.spec")).map_err(|e| e.to_string())?;
    if pinned != mpf_apisetschema_runtime::SPEC {
        return Err("committed apisetschema.spec differs from the pinned source".into());
    }
    let derived = wine_sources::derive(&cache)?;
    let section = mpf_apisetschema_runtime::section()?;
    if section != derived.section {
        let at = section
            .iter()
            .zip(&derived.section)
            .position(|(a, b)| a != b)
            .unwrap_or(section.len().min(derived.section.len()));
        return Err(format!(
            "runtime section ({:#x} bytes) differs from the derivation ({:#x}) at {at:#x}",
            section.len(),
            derived.section.len()
        ));
    }
    for machine in [
        mpf_apisetschema_runtime::MACHINE_AMD64,
        mpf_apisetschema_runtime::MACHINE_I386,
    ] {
        if mpf_apisetschema_runtime::coff_object(machine)?[60..] != derived.section[..] {
            return Err("COFF object data differs from the derivation".into());
        }
    }
    if derived.entries.len() != 672
        || derived
            .entries
            .iter()
            .filter(|e| e.values.is_empty())
            .count()
            == 0
    {
        return Err("unexpected entry inventory".into());
    }
    Ok(())
}
