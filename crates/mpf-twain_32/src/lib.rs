//! Export-resolution subset of Wine's `dlls/twain_32`.
//!
//! The Wine spec forwards `DSM_Entry` to `twaindsm.DSM_Entry`; this crate models that
//! export lookup without implementing the Source Manager itself.
pub const MODULE: &str = "twain_32.dll";
pub const ARCHITECTURE: &str = "i386";
pub const EXPORT_DECLARATIONS: usize = 1;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 1;

/// A forwarded export and its target symbol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ForwardedExport {
    pub name: &'static str,
    pub target_module: &'static str,
    pub target_name: &'static str,
}

const EXPORTS: &[ForwardedExport] = &[ForwardedExport {
    name: "DSM_Entry",
    target_module: "twaindsm",
    target_name: "DSM_Entry",
}];

/// Resolves an export declared by Wine's `dlls/twain_32/twain_32.spec`.
///
/// Wine's `dlls/twain_32/tests/dsm.c` looks up `DSM_Entry` from `twain_32.dll` on i386.
pub fn resolve_export(name: &str) -> Option<&'static ForwardedExport> {
    EXPORTS.iter().find(|export| export.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "twain_32.dll");
        assert_eq!(ARCHITECTURE, "i386");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (1, 0, 1)
        );
    }
}
