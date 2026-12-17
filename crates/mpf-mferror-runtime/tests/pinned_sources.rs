//! Opt-in check (`MPF_MFERROR_RUNTIME_SOURCES=1`) that the source-owned inputs
//! equal what the pinned Wine 11.22 sources in `target/wine` produce: the
//! committed `mferror.mc` is byte-identical, `translations.tsv` regenerates
//! exactly from `po/*.po`, and every runtime table equals the independent
//! derivation. Source hashes are audited by the live oracle.
use std::{env, ffi::OsStr, fs, path::Path};
#[path = "data/wine_sources.rs"]
mod wine_sources;

#[test]
fn source_owned_inputs_regenerate_from_pinned_wine() -> Result<(), String> {
    if env::var_os("MPF_MFERROR_RUNTIME_SOURCES").as_deref() != Some(OsStr::new("1")) {
        eprintln!("skipped: set MPF_MFERROR_RUNTIME_SOURCES=1 with pinned target/wine sources");
        return Ok(());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = root.join("target/wine");
    let pinned = fs::read(cache.join("dlls/mferror/mferror.mc")).map_err(|e| e.to_string())?;
    if pinned != mpf_mferror_runtime::MESSAGE_SOURCE.as_bytes() {
        return Err("committed mferror.mc differs from the pinned source".into());
    }
    let derived = wine_sources::derive(&cache)?;
    let tsv = wine_sources::tsv(&derived);
    if tsv != mpf_mferror_runtime::TRANSLATIONS {
        let out = root.join("target/mferror-runtime/translations.derived.tsv");
        fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&out, tsv).map_err(|e| e.to_string())?;
        return Err(format!(
            "translations.tsv does not regenerate from pinned po files; derived copy: {}",
            out.display()
        ));
    }
    if derived.tables != mpf_mferror_runtime::resources()? {
        return Err("runtime tables differ from the independent derivation".into());
    }
    let messages = mpf_mferror_runtime::parse_messages(mpf_mferror_runtime::MESSAGE_SOURCE)?;
    let mut ids: Vec<u32> = messages.iter().map(|m| m.id).collect();
    ids.sort();
    if ids != derived.english.iter().map(|m| m.0).collect::<Vec<_>>() {
        return Err("message ids differ".into());
    }
    Ok(())
}
