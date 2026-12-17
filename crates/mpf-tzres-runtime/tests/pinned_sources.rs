//! Opt-in check (`MPF_TZRES_RUNTIME_SOURCES=1`) that the source-owned inputs
//! equal what the pinned Wine 11.22 sources in `target/wine` produce: the
//! committed rc is byte-identical, `translations.tsv` regenerates exactly from
//! `po/*.po`, and every resource leaf equals the independent derivation.
//! Source hashes are audited by the live oracle.
use std::{env, ffi::OsStr, fs, path::Path};
#[path = "data/wine_sources.rs"]
mod wine_sources;

#[test]
fn source_owned_inputs_regenerate_from_pinned_wine() -> Result<(), String> {
    if env::var_os("MPF_TZRES_RUNTIME_SOURCES").as_deref() != Some(OsStr::new("1")) {
        eprintln!("skipped: set MPF_TZRES_RUNTIME_SOURCES=1 with pinned target/wine sources");
        return Ok(());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = root.join("target/wine");
    let pinned = fs::read(cache.join("dlls/tzres/tzres.rc")).map_err(|e| e.to_string())?;
    if pinned != mpf_tzres_runtime::RC_SOURCE.as_bytes() {
        return Err("committed tzres.rc differs from the pinned source".into());
    }
    let derived = wine_sources::derive(&cache)?;
    let tsv = wine_sources::tsv(&derived);
    if tsv != mpf_tzres_runtime::TRANSLATIONS {
        let out = root.join("target/tzres-runtime/translations.derived.tsv");
        fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&out, tsv).map_err(|e| e.to_string())?;
        return Err(format!(
            "translations.tsv does not regenerate from pinned po files; derived copy: {}",
            out.display()
        ));
    }
    let runtime: Vec<wine_sources::Leaf> = mpf_tzres_runtime::resources()?
        .into_iter()
        .map(|r| (6, format!("#{}", r.name), r.language, r.data))
        .collect();
    if runtime != derived.leaves {
        let at = runtime
            .iter()
            .zip(&derived.leaves)
            .position(|(a, b)| a != b)
            .unwrap_or(runtime.len().min(derived.leaves.len()));
        return Err(format!(
            "runtime leaves ({}) differ from the derivation ({}) at index {at}",
            runtime.len(),
            derived.leaves.len()
        ));
    }
    let english: Vec<(u32, String)> = mpf_tzres_runtime::source()?
        .into_iter()
        .map(|(id, s)| (u32::from(id), s))
        .collect();
    if english != derived.english.into_iter().collect::<Vec<_>>() || runtime.len() != 2795 {
        return Err("English strings or leaf count differ".into());
    }
    Ok(())
}
