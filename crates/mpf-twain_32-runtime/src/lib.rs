//! Source contract for Wine 11.22's i386-only, data-only `twain_32.dll`.
//!
//! The PE contains a single forwarder, `DSM_Entry` -> `twaindsm.DSM_Entry`, and
//! no executable code. The native image builder uses Wine's pinned spec and
//! Makefile inputs; `mpf-twain_32` exposes the portable export model.

pub use mpf_twain_32::{resolve_export, ForwardedExport};

pub const MODULE: &str = "twain_32.dll";
pub const TARGET_MODULE: &str = "twaindsm.dll";
pub const EXPORT: &str = "DSM_Entry";
pub const FORWARDER: &str = "twaindsm.DSM_Entry";
pub const ARCHITECTURE: &str = "i386";
pub const DATA_ONLY: bool = true;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_wine_sources_define_only_the_i386_data_forwarder() {
        let makefile = include_str!("../tests/data/Makefile.in");
        let spec = include_str!("../tests/data/twain_32.spec");
        assert!(makefile.contains("MODULE    = twain_32.dll"));
        assert!(makefile.contains("ENABLE_ARCHS = i386"));
        assert!(makefile.contains("EXTRADLLFLAGS = -Wb,--data-only"));
        assert_eq!(
            spec.trim(),
            "@ stdcall DSM_Entry(ptr ptr long long long ptr) twaindsm.DSM_Entry"
        );
        assert_eq!(
            (
                MODULE,
                TARGET_MODULE,
                EXPORT,
                FORWARDER,
                ARCHITECTURE,
                DATA_ONLY
            ),
            (
                "twain_32.dll",
                "twaindsm.dll",
                "DSM_Entry",
                "twaindsm.DSM_Entry",
                "i386",
                true
            )
        );
        assert_eq!(
            resolve_export(EXPORT),
            Some(&ForwardedExport {
                name: EXPORT,
                target_module: "twaindsm",
                target_name: EXPORT,
            })
        );
        assert_eq!(resolve_export("unknown"), None);
    }
}
