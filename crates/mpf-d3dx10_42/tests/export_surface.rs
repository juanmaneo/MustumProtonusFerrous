//! Export surface of Wine's `dlls/d3dx10_42/d3dx10_42.spec`.
//!
//! The spec leaves eight exports unforwarded (local to this DLL) and forwards the rest to
//! `d3dx10_43`. The test reads the spec text directly, so it does not depend on the resolver
//! under test to define which names are exports.

use mpf_d3dx10_42::{resolve_export, ExportResolution};

const SPEC: &str = include_str!("../src/d3dx10_42.spec");

const LOCAL_EXPORTS: [&str; 8] = [
    "D3DX10CheckVersion",
    "D3DX10CompileFromMemory",
    "D3DX10CreateEffectFromFileA",
    "D3DX10CreateEffectFromFileW",
    "D3DX10CreateEffectFromMemory",
    "D3DX10CreateEffectFromResourceA",
    "D3DX10CreateEffectFromResourceW",
    "D3DX10PreprocessShaderFromMemory",
];

fn spec_entries() -> Vec<(&'static str, bool)> {
    SPEC.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("@ stdcall ")?;
            let name = rest.split('(').next()?;
            let forwarded = rest.split_whitespace().last()?.contains('.');
            Some((name, forwarded))
        })
        .collect()
}

#[test]
fn spec_declares_the_expected_number_of_exports() {
    let entries = spec_entries();
    assert_eq!(entries.len(), 176);
    assert_eq!(
        entries.iter().filter(|(_, forwarded)| !forwarded).count(),
        8
    );
}

#[test]
fn unforwarded_spec_entries_are_exactly_the_local_exports() {
    let mut local: Vec<&str> = spec_entries()
        .into_iter()
        .filter(|(_, forwarded)| !forwarded)
        .map(|(name, _)| name)
        .collect();
    local.sort_unstable();

    let mut expected = LOCAL_EXPORTS.to_vec();
    expected.sort_unstable();
    assert_eq!(local, expected);
}

#[test]
fn every_spec_export_resolves_as_the_spec_declares_it() {
    for (name, forwarded) in spec_entries() {
        let resolution = resolve_export(name);
        if forwarded {
            assert_eq!(
                resolution,
                Some(ExportResolution::Forwarded {
                    module: "d3dx10_43",
                    name,
                }),
                "{name}"
            );
        } else {
            assert_eq!(resolution, Some(ExportResolution::Local), "{name}");
        }
    }
}

#[test]
fn local_exports_resolve_to_local() {
    for name in LOCAL_EXPORTS {
        assert_eq!(
            resolve_export(name),
            Some(ExportResolution::Local),
            "{name}"
        );
    }
}
