//! Builds Wine 11.22's data-only `shdoclc.dll` from the source-owned rc,
//! headers, HTML and translations in `crates/mpf-shdoclc-runtime`.

use std::path::{Path, PathBuf};

pub use crate::data_only_dll::BuildOptions;
use crate::data_only_dll::{self, ResName, Resource, Spec};

type Result<T> = std::result::Result<T, String>;

fn resources() -> Result<Vec<Resource>> {
    Ok(mpf_shdoclc_runtime::resources()?
        .into_iter()
        .map(|r| Resource {
            kind: ResName::Id(r.kind),
            name: match r.name {
                mpf_shdoclc_runtime::ResName::Id(id) => ResName::Id(id),
                mpf_shdoclc_runtime::ResName::Name(s) => ResName::Name(s),
            },
            language: r.language,
            data: r.data,
        })
        .collect())
}

pub const SPEC: Spec = Spec {
    name: "shdoclc",
    output_filename: "shdoclc.dll",
    krate: "crates/mpf-shdoclc-runtime",
    inputs: &[
        "shdoclc.rc",
        "shdoclc.h",
        "mshtmcid.h",
        "ERROR.HTM",
        "translations.tsv",
    ],
    resources,
    res_file: mpf_shdoclc_runtime::res_file,
};

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    data_only_dll::parse_options(args, &SPEC)
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    data_only_dll::build_with_options(root, options, &SPEC)
}
