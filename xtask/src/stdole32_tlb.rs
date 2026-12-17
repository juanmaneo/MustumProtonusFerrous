//! Builds Wine 11.22's data-only `stdole32.tlb` PE wrapper from the
//! source-owned IDL, SLTG generator and registration/version resources.
//! Both targets carry the Win32 typelib; only the registry resource name
//! selects the wrapper architecture. No Rust Windows libraries are needed.

use std::path::{Path, PathBuf};

pub use crate::data_only_dll::BuildOptions;
use crate::data_only_dll::{self, ResName, Resource, Spec, Target};

type Result<T> = std::result::Result<T, String>;

fn resource_name(name: mpf_stdole32_runtime::resources::ResName) -> ResName {
    match name {
        mpf_stdole32_runtime::resources::ResName::Name(name) => ResName::Name(name),
        mpf_stdole32_runtime::resources::ResName::Id(id) => ResName::Id(id),
    }
}

fn resources(is_x86: bool) -> Result<Vec<Resource>> {
    Ok(mpf_stdole32_runtime::resources::resources(is_x86)?
        .into_iter()
        .map(|resource| Resource {
            kind: resource_name(resource.kind),
            name: resource_name(resource.name),
            language: resource.language,
            data: resource.data,
        })
        .collect())
}

const SPEC_X86_64: Spec = Spec {
    name: "stdole32",
    output_filename: "stdole32.tlb",
    krate: "crates/mpf-stdole32-runtime",
    inputs: &[
        "data/std_ole_v1.idl",
        "src/lib.rs",
        "src/sltg.rs",
        "src/resources.rs",
    ],
    resources: || resources(false),
    res_file: || mpf_stdole32_runtime::resources::res_file(false),
};

const SPEC_I686: Spec = Spec {
    resources: || resources(true),
    res_file: || mpf_stdole32_runtime::resources::res_file(true),
    ..SPEC_X86_64
};

fn spec(target: Target) -> &'static Spec {
    match target {
        Target::X86_64 => &SPEC_X86_64,
        Target::I686 => &SPEC_I686,
    }
}

pub fn parse_options(args: &[&str]) -> Result<BuildOptions> {
    data_only_dll::parse_options(args, &SPEC_X86_64)
}

pub fn build_with_options(root: &Path, options: BuildOptions) -> Result<PathBuf> {
    data_only_dll::build_with_options(root, options, spec(options.target))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_accept_both_targets_without_rust_dll_builds() {
        assert_eq!(parse_options(&[]).unwrap(), BuildOptions::default());
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", Target::X86_64),
            ("i686-pc-windows-gnu", Target::I686),
        ] {
            assert_eq!(
                parse_options(&["--target", triple]).unwrap(),
                BuildOptions {
                    target,
                    build_std: false,
                }
            );
            assert!(parse_options(&["--target", triple, "--build-std"]).is_err());
            assert_eq!(
                build_with_options(
                    Path::new("/nonexistent"),
                    BuildOptions {
                        target,
                        build_std: true,
                    },
                )
                .unwrap_err(),
                "stdole32-tlb has no Rust DLL code; --build-std is not applicable"
            );
        }
        for args in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "aarch64-pc-windows-gnu"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--unknown"],
        ] {
            assert!(parse_options(&args).is_err(), "{args:?}");
        }
        assert!(parse_options(&["--unknown"])
            .unwrap_err()
            .contains("stdole32-tlb"));
    }

    #[test]
    fn target_callbacks_preserve_all_three_resource_keys_and_payloads() {
        for (target, is_x86, arch) in [
            (Target::X86_64, false, "X86_64"),
            (Target::I686, true, "I386"),
        ] {
            let spec = spec(target);
            assert_eq!(spec.name, "stdole32");
            assert_eq!(spec.output_filename, "stdole32.tlb");
            let leaves = (spec.resources)().unwrap();
            assert_eq!(leaves.len(), 3);
            crate::data_only_dll::tests::assert_resource_tree_parity(target, &leaves);
            let expected = mpf_stdole32_runtime::resources::resources(is_x86).unwrap();
            for (got, want) in leaves.iter().zip(expected) {
                assert_eq!(got.kind, resource_name(want.kind));
                assert_eq!(got.name, resource_name(want.name));
                assert_eq!(got.language, want.language);
                assert_eq!(got.data, want.data);
            }
            assert_eq!(leaves[0].kind, ResName::Name("TYPELIB".into()));
            assert_eq!(leaves[0].name, ResName::Id(1));
            assert_eq!(leaves[0].data, mpf_stdole32_runtime::typelib());
            assert_eq!(leaves[1].kind, ResName::Name("WINE_REGISTRY".into()));
            assert_eq!(
                leaves[1].name,
                ResName::Name(format!("DLLS/STDOLE32.TLB/{arch}-WINDOWS/STD_OLE_V1_T.RES"))
            );
            assert_eq!(leaves[2].kind, ResName::Id(16));
            assert_eq!(leaves[2].name, ResName::Id(1));
            assert!(leaves.iter().all(|leaf| leaf.language == 0));
            assert_eq!(
                (spec.res_file)().unwrap(),
                mpf_stdole32_runtime::resources::res_file(is_x86).unwrap()
            );
        }
        let x64 = (SPEC_X86_64.resources)().unwrap();
        let mut x86 = (SPEC_I686.resources)().unwrap();
        assert_ne!(x64[1].name, x86[1].name);
        x86[1].name = x64[1].name.clone();
        assert_eq!(x64, x86);
    }
}
