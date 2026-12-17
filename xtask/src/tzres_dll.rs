//! Builds Wine 11.22's data-only `tzres.dll` from the source-owned rc and
//! translations in `crates/mpf-tzres-runtime`.

use std::path::{Path, PathBuf};

pub use crate::data_only_dll::BuildOptions;
use crate::data_only_dll::{self, ResName, Resource, Spec};

type Result<T> = std::result::Result<T, String>;

fn resources() -> Result<Vec<Resource>> {
    Ok(mpf_tzres_runtime::resources()?
        .into_iter()
        .map(|r| Resource {
            kind: ResName::Id(mpf_tzres_runtime::RT_STRING),
            name: ResName::Id(r.name),
            language: r.language,
            data: r.data,
        })
        .collect())
}

pub const SPEC: Spec = Spec {
    name: "tzres",
    output_filename: "tzres.dll",
    krate: "crates/mpf-tzres-runtime",
    inputs: &["tzres.rc", "translations.tsv"],
    resources,
    res_file: mpf_tzres_runtime::res_file,
};

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    data_only_dll::parse_options(args, &SPEC)
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    data_only_dll::build_with_options(root, options, &SPEC)
}
