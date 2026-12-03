//! Export lookup based on Wine's `dlls/d3dx10_42/d3dx10_42.spec`.
//!
//! The spec is embedded from the Wine source tree and kept verbatim in this crate. Wine's
//! forwarding entries are resolved explicitly rather than treating every declared export as a
//! local implementation.

const WINE_SPEC: &str = include_str!("d3dx10_42.spec");

/// How Wine's spec resolves an export from `d3dx10_42`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportResolution {
    /// The export is implemented by this DLL rather than forwarded to another module.
    Local,
    /// The export is forwarded to the specified module and symbol.
    Forwarded {
        /// Forwarding module, as written in Wine's spec (for example, `d3dx10_43`).
        module: &'static str,
        /// Target symbol in the forwarding module.
        name: &'static str,
    },
}

/// Resolves an export using the Wine spec for `d3dx10_42`.
///
/// Returns `None` if the name is not exported by this DLL. Export names are case-sensitive, as
/// they are in PE export tables.
pub fn resolve_export(name: &str) -> Option<ExportResolution> {
    WINE_SPEC
        .lines()
        .filter_map(parse_spec_line)
        .find_map(|(export_name, resolution)| (export_name == name).then_some(resolution))
}

fn parse_spec_line(line: &'static str) -> Option<(&'static str, ExportResolution)> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "@" || fields.next()? != "stdcall" {
        return None;
    }

    let signature = fields.next()?;
    let export_name = signature.split_once('(')?.0;
    if !signature.contains(')') {
        loop {
            if fields.next()?.contains(')') {
                break;
            }
        }
    }

    let resolution = match fields.next() {
        None => ExportResolution::Local,
        Some(target) => {
            let (module, name) = target.split_once('.')?;
            if module.is_empty() || name.is_empty() {
                return None;
            }
            ExportResolution::Forwarded { module, name }
        }
    };

    Some((export_name, resolution))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_forwarded_exports_to_the_spec_target() {
        assert_eq!(
            resolve_export("D3DX10CreateThreadPump"),
            Some(ExportResolution::Forwarded {
                module: "d3dx10_43",
                name: "D3DX10CreateThreadPump",
            })
        );
        assert_eq!(
            resolve_export("D3DXMatrixMultiply"),
            Some(ExportResolution::Forwarded {
                module: "d3dx10_43",
                name: "D3DXMatrixMultiply",
            })
        );
    }

    #[test]
    fn resolves_local_exports_and_rejects_missing_exports() {
        assert_eq!(
            resolve_export("D3DX10CheckVersion"),
            Some(ExportResolution::Local)
        );
        assert_eq!(resolve_export("D3DX10NotAnExport"), None);
        assert_eq!(resolve_export("d3dx10checkversion"), None);
    }

    #[test]
    fn rejects_malformed_spec_lines() {
        for line in [
            "",
            "@",
            "# comment stdcall",
            "@ cdecl Foo()",
            "@ stdcall",
            "@ stdcall Foo",
            "@ stdcall Foo(ptr long",
            "@ stdcall Foo() nodot",
            "@ stdcall Foo() .name",
            "@ stdcall Foo() module.",
        ] {
            assert_eq!(parse_spec_line(line), None, "{line:?}");
        }
    }
}
