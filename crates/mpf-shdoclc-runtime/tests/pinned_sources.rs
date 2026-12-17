//! Opt-in check (`MPF_SHDOCLC_RUNTIME_SOURCES=1`) that the source-owned inputs
//! equal what the pinned Wine 11.22 sources in `target/wine` produce: the
//! committed rc, headers and HTML are byte-identical, `translations.tsv`
//! regenerates exactly from `po/*.po`, and every resource leaf equals the
//! independent derivation. Source hashes are audited by the live oracle.
use mpf_shdoclc_runtime::ResName;
use std::{env, ffi::OsStr, fs, path::Path};
#[path = "data/wine_sources.rs"]
mod wine_sources;

#[test]
fn source_owned_inputs_regenerate_from_pinned_wine() -> Result<(), String> {
    if env::var_os("MPF_SHDOCLC_RUNTIME_SOURCES").as_deref() != Some(OsStr::new("1")) {
        eprintln!("skipped: set MPF_SHDOCLC_RUNTIME_SOURCES=1 with pinned target/wine sources");
        return Ok(());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = root.join("target/wine");
    for (path, committed) in [
        (
            "dlls/shdoclc/shdoclc.rc",
            mpf_shdoclc_runtime::RC_SOURCE.as_bytes(),
        ),
        (
            "dlls/shdoclc/shdoclc.h",
            mpf_shdoclc_runtime::RC_HEADER.as_bytes(),
        ),
        (
            "include/mshtmcid.h",
            mpf_shdoclc_runtime::MSHTMCID_HEADER.as_bytes(),
        ),
        ("dlls/shdoclc/ERROR.HTM", mpf_shdoclc_runtime::ERROR_HTM),
    ] {
        let pinned = fs::read(cache.join(path)).map_err(|e| format!("{path}: {e}"))?;
        if pinned != committed {
            return Err(format!(
                "committed copy of {path} differs from the pinned source"
            ));
        }
    }
    let derived = wine_sources::derive(&cache)?;
    let tsv = wine_sources::tsv(&derived);
    if tsv != mpf_shdoclc_runtime::TRANSLATIONS {
        let out = root.join("target/shdoclc-runtime/translations.derived.tsv");
        fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&out, tsv).map_err(|e| e.to_string())?;
        return Err(format!(
            "translations.tsv does not regenerate from pinned po files; derived copy: {}",
            out.display()
        ));
    }
    let runtime: Vec<wine_sources::Leaf> = mpf_shdoclc_runtime::resources()?
        .into_iter()
        .map(|r| {
            let name = match r.name {
                ResName::Id(n) => format!("#{n}"),
                ResName::Name(s) => s,
            };
            (r.kind, name, r.language, r.data)
        })
        .collect();
    if runtime.len() != derived.leaves.len() {
        return Err(format!(
            "runtime has {} leaves, derivation {}",
            runtime.len(),
            derived.leaves.len()
        ));
    }
    for (a, b) in runtime.iter().zip(&derived.leaves) {
        if a != b {
            return Err(format!(
                "leaf differs: runtime ({}, {}, {:04x}, {} bytes) vs derived ({}, {}, {:04x}, {} bytes)",
                a.0,
                a.1,
                a.2,
                a.3.len(),
                b.0,
                b.1,
                b.2,
                b.3.len()
            ));
        }
    }
    let languages: Vec<&str> = derived.translations.iter().map(|t| t.0.as_str()).collect();
    let all: Vec<&str> = wine_sources::LANGUAGES.iter().map(|l| l.0).collect();
    if languages.iter().any(|l| !all.contains(l)) || derived.leaves.len() != 118 {
        return Err("unexpected language set or leaf count".into());
    }
    Ok(())
}
